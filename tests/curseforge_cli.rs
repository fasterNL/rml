//! CurseForge through the binary, with a local server in place of the site.
#![cfg(all(
    feature = "curseforge",
    feature = "instances",
    feature = "resman-mods",
    feature = "fabric"
))]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

use rmlib::extra::curseforge::fingerprint;
use rmlib::extra::modrinth::hash::sha1_bytes;
use serde_json::{Value, json};
use tempfile::TempDir;

const KEY: &str = "$2a$10$key-of-a-test";

#[derive(Default)]
struct Data {
    projects: Vec<Value>,
    files: Vec<Value>,
    contents: HashMap<String, Vec<u8>>,
    fail: Option<u16>,
    seen: Vec<String>,
}

struct Site {
    base: String,
    data: Arc<Mutex<Data>>,
}

impl Data {
    fn answer(&self, path: &str, query: &str, body: &Value) -> Option<Value> {
        let has = |list: &Value, item: &Value| list.as_array().is_some_and(|l| l.contains(item));
        let id = |text: &str| Some(json!(text.parse::<u32>().ok()?));
        let of = |all: &[Value], key: &str, wanted: &Value| -> Vec<Value> {
            all.iter().filter(|v| v[key] == *wanted).cloned().collect()
        };
        let page = |all: Vec<Value>| {
            json!({"pagination": {"index": 0, "pageSize": 50, "resultCount": all.len(),
                "totalCount": all.len()}, "data": all})
        };
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        Some(match parts[..] {
            ["v1", "mods", "search"] => {
                let slug = query.split('&').find_map(|pair| pair.strip_prefix("slug="));
                let fits = |p: &&Value| slug.is_none_or(|slug| p["slug"] == slug);
                page(self.projects.iter().filter(fits).cloned().collect())
            }
            ["v1", "mods"] => {
                let known = self.projects.iter();
                let known = known.filter(|p| has(&body["modIds"], &p["id"]));
                json!({"data": known.collect::<Vec<_>>()})
            }
            ["v1", "mods", "files"] => {
                let known = self.files.iter();
                let known = known.filter(|f| has(&body["fileIds"], &f["id"]));
                json!({"data": known.collect::<Vec<_>>()})
            }
            ["v1", "fingerprints", "432"] => {
                let known = self.files.iter();
                let known = known.filter(|f| has(&body["fingerprints"], &f["fileFingerprint"]));
                let known = known.map(|f| json!({"id": f["modId"], "file": f}));
                json!({"data": {"exactMatches": known.collect::<Vec<_>>()}})
            }
            ["v1", "categories"] => json!({"data": [
                {"id": 6, "name": "Mods", "isClass": true},
                {"id": 420, "name": "Stor\u{1b}[2Jage", "classId": 6},
            ]}),
            ["v1", "mods", project] => {
                json!({"data": of(&self.projects, "id", &id(project)?).pop()?})
            }
            ["v1", "mods", project, "files"] => {
                let mut files = of(&self.files, "modId", &id(project)?);
                files.reverse();
                page(files)
            }
            ["v1", "mods", _, "files", file] => {
                json!({"data": of(&self.files, "id", &id(file)?).pop()?})
            }
            ["v1", "mods", _, "description"] => {
                json!({"data": "<h2>About</h2><script>bad()</script><p>A &amp; B</p>"})
            }
            ["v1", "mods", _, "files", _, "changelog"] => {
                json!({"data": "<ul><li>Fixed</li></ul>"})
            }
            _ => return None,
        })
    }

    fn respond(&mut self, stream: &TcpStream) -> (u16, Vec<u8>) {
        let mut reader = BufReader::new(stream);
        let (mut first, mut length, mut key) = (String::new(), 0, None);
        reader.read_line(&mut first).unwrap();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() <= 2 {
                break;
            }
            let (name, value) = line.split_once(':').unwrap_or_default();
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap(),
                "x-api-key" => key = Some(value.trim().to_string()),
                _ => {}
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let address = first.split(' ').nth(1).unwrap();
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        self.seen.push(path.to_string());
        if let Some(status) = self.fail {
            return (status, b"some \x1b[2Jpage".to_vec());
        }
        if let Some(content) = self.contents.get(path) {
            return (200, content.clone());
        }
        if key.as_deref() != Some(KEY) {
            return (403, Vec::new());
        }
        let body = serde_json::from_slice(&body).unwrap_or_default();
        let answer = self.answer(path, query, &body);
        answer.map_or((404, Vec::new()), |a| (200, a.to_string().into_bytes()))
    }
}

impl Site {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let data: Arc<Mutex<Data>> = Arc::default();
        let served = Arc::clone(&data);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let (status, body) = served.lock().unwrap().respond(&stream);
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        Self { base, data }
    }

    fn project(&self, id: u32, class: u32, slug: &str, launchers: bool) {
        self.data.lock().unwrap().projects.push(json!({
            "id": id, "classId": class, "slug": slug, "name": format!("Pro\u{1b}[2Jject {slug}"),
            "summary": "About it", "downloadCount": 5, "authors": [{"name": "someone"}],
            "links": {"websiteUrl": format!("https://www.curseforge.com/minecraft/x/{slug}")},
            "allowModDistribution": launchers, "latestFilesIndexes": [],
        }));
    }

    fn file(&self, id: u32, project: u32, name: &str, content: &[u8], needs: &[u32]) {
        let mut data = self.data.lock().unwrap();
        let path = format!("/{id}/{name}");
        let needs: Vec<Value> = needs
            .iter()
            .map(|id| json!({"modId": id, "relationType": 3}))
            .collect();
        let of = |p: &&mut Value| p["id"] == project;
        let owner = data.projects.iter_mut().find(of).unwrap();
        let open = owner["allowModDistribution"] == true;
        owner["latestFilesIndexes"] = json!([{
            "gameVersion": "1.21.1", "fileId": id, "filename": name, "releaseType": 1,
            "modLoader": 4,
        }]);
        data.contents.insert(path.clone(), content.to_vec());
        data.files.push(json!({
            "id": id, "modId": project, "displayName": format!("v{id}"), "fileName": name,
            "releaseType": 1, "isAvailable": true, "fileLength": content.len(),
            "fileDate": format!("2024-01-01T00:00:{:02}Z", id % 60),
            "hashes": [{"value": sha1_bytes(content), "algo": 1}],
            "gameVersions": ["1.21.1", "Fabric"], "dependencies": needs,
            "fileFingerprint": fingerprint(content),
            "downloadUrl": open.then(|| format!("{}{path}", self.base)),
        }));
    }

    fn seen(&self) -> Vec<String> {
        std::mem::take(&mut self.data.lock().unwrap().seen)
    }
}

struct Home {
    root: TempDir,
    site: Site,
    key: Option<&'static str>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn quoted(word: &str) -> String {
    let quote = if cfg!(windows) { '"' } else { '\'' };
    format!("{quote}{word}{quote}")
}

impl Home {
    fn new() -> Self {
        let home = Self {
            root: TempDir::new().unwrap(),
            site: Site::start(),
            key: Some(KEY),
        };
        std::fs::create_dir(home.path("temp")).unwrap();
        std::fs::create_dir(home.path("browser")).unwrap();
        home
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("RML_") {
                command.env_remove(name);
            }
        }
        command
            .env_remove("CURSEFORGE_API_KEY")
            .envs(self.key.map(|key| ("CURSEFORGE_API_KEY", key)))
            .current_dir(root)
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("APPDATA", root.join("config"))
            .env("LOCALAPPDATA", root.join("config"))
            .env("TMPDIR", root.join("temp"))
            .env("TEMP", root.join("temp"))
            .env("TMP", root.join("temp"))
            .env("RML_INSTANCES_PATH", root.join("instances"))
            // Nothing may reach the real services
            .env("RML_MODRINTH_API", format!("{}/modrinth", self.site.base))
            .env("RML_CURSEFORGE_API", &self.site.base)
            .args(args)
            .stdin(Stdio::null());
        let output = command.output().unwrap();
        let all = [&output.stdout[..], &output.stderr].concat();
        assert_eq!(output.status.code(), Some(code), "{args:?} {}", text(&all));
        assert!(!text(&all).contains("key-of-a-test"), "{args:?}");
        // Of what the site says; colors of rml are fine
        assert!(!text(&all).contains("\u{1b}[2J"), "{args:?} {}", text(&all));
        output
    }

    fn json(&self, args: &[&str], code: i32) -> Value {
        serde_json::from_slice(&self.run(args, code).stdout).unwrap()
    }

    /// A pack with one mod of each project; the last one is optional.
    fn pack(&self, version: &str, loader: &str, files: &[(u32, u32)]) -> Vec<u8> {
        let files: Vec<Value> = files
            .iter()
            .enumerate()
            .map(|(at, (project, file))| {
                let required = at + 1 < files.len();
                json!({"projectID": project, "fileID": file, "required": required})
            })
            .collect();
        let manifest = json!({
            "manifestType": "minecraftModpack", "manifestVersion": 1, "name": "Fun",
            "version": version, "author": "x", "overrides": "overrides", "files": files,
            "minecraft": {"version": "1.21.1", "modLoaders": [{"id": loader, "primary": true}]},
        });
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("manifest.json", options).unwrap();
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        zip.start_file("overrides/config/a.txt", options).unwrap();
        zip.write_all(version.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    fn with_mods() -> Self {
        let home = Self::new();
        home.site.project(1, 6, "free", true);
        home.site.project(2, 6, "closed", false);
        home.site.project(3, 6, "extra", true);
        home.site.file(101, 1, "free-1.jar", b"free 1", &[]);
        home.site.file(102, 2, "closed-1.jar", b"closed 1", &[]);
        home.site.file(103, 3, "extra-1.jar", b"extra 1", &[]);
        home
    }
}

#[test]
fn without_a_key_it_says_where_to_get_one() {
    let mut home = Home::with_mods();
    for key in [None, Some(""), Some("  ")] {
        home.key = key;
        let error = text(&home.run(&["curseforge", "search", "x"], 1).stderr);
        assert!(error.contains("https://console.curseforge.com"), "{error}");
        assert!(error.contains("CURSEFORGE_API_KEY"), "{error}");
    }
    let pack = home.pack("1", "fabric-0.16.0", &[(1, 101)]);
    std::fs::write(home.path("a.zip"), pack).unwrap();
    let error = text(&home.run(&["instance", "install", "a.zip"], 1).stderr);
    assert!(error.contains("needs an API key"), "{error}");
    assert!(home.site.seen().is_empty());

    // A key that cannot be sent is not repeated
    home.key = Some("key-of-a-test\u{7f}");
    let error = text(&home.run(&["curseforge", "search", "x"], 1).stderr);
    assert!(error.contains("CURSEFORGE_API_KEY"), "{error}");
}

#[test]
fn the_site_is_searched_and_shown() {
    let home = Home::with_mods();
    home.site.file(104, 1, "free-2.jar", b"free 2", &[3]);
    let run = |args: &[&str]| text(&home.run(&[&["curseforge"], args].concat(), 0).stdout);

    let found = run(&["search", "free", "-t", "mod"]);
    assert!(found.contains("Project free (free) [mod]"), "{found}");
    let found = home.json(&["curseforge", "search", "--json"], 0);
    assert_eq!(found["total_hits"], 3);
    let project = run(&["project", "closed"]);
    assert!(project.contains("only a browser"), "{project}");
    let project = run(&["project", "1", "--description"]);
    assert!(project.contains("## About\nA & B"), "{project}");
    assert!(!project.contains("bad()"), "{project}");
    let files = run(&["files", "free"]);
    let lines: Vec<&str> = files.lines().collect();
    assert_eq!(lines.len(), 2, "{files}");
    assert!(
        lines[0].starts_with("104\t2024-01-01\tfree-2.jar"),
        "{files}"
    );
    let file = run(&["file", "free", "104"]);
    assert!(file.contains("- required: Project extra (3)"), "{file}");
    assert!(file.contains("- Fixed"), "{file}");
    assert_eq!(run(&["categories"]), "420\tStorage\n");

    std::fs::write(home.path("known.jar"), b"closed 1").unwrap();
    std::fs::write(home.path("unknown.jar"), b"other").unwrap();
    let known = run(&["identify", "known.jar"]);
    assert!(
        known.contains("Project closed (2), file 102 v102"),
        "{known}"
    );
    let both = ["curseforge", "identify", "known.jar", "unknown.jar"];
    let both = text(&home.run(&both, 1).stdout);
    assert!(both.contains("unknown.jar: not on CurseForge"), "{both}");
    let both = ["curseforge", "identify", "known.jar", "unknown.jar", "-j"];
    let both = home.json(&both, 1);
    assert_eq!(both[0]["file"]["id"], 102, "{both}");
    assert!(both[1]["file"].is_null(), "{both}");

    for (args, says) in [
        (&["project", "nothing"][..], "nothing"),
        (&["files", "99"], "99"),
        (&["search", "--loader", "fabric"], "--game-version"),
        (&["search", "--limit", "51"], "51"),
        (&["search", "--page", "201", "--limit", "50"], "10000"),
    ] {
        let code = if says.starts_with("--g") || says == "51" {
            2
        } else {
            1
        };
        let error = home.run(&[&["curseforge"], args].concat(), code);
        assert!(text(&error.stderr).contains(says), "{args:?} {error:?}");
    }
}

#[test]
fn refusals_of_the_site_are_explained() {
    let home = Home::with_mods();
    for (status, says) in [(403, "key"), (429, "too many"), (500, "500")] {
        home.site.data.lock().unwrap().fail = Some(status);
        let error = text(&home.run(&["curseforge", "project", "1"], 1).stderr);
        assert!(error.contains(says), "{status} {error}");
        assert!(home.site.seen().len() < 6);
    }
}

#[test]
fn files_go_into_a_folder_with_what_they_need() {
    let home = Home::with_mods();
    home.site.file(104, 1, "free-2.jar", b"free 2", &[2, 3]);
    let install = [
        "curseforge",
        "install",
        "free",
        "--deps",
        "--game-path",
        "game",
    ];
    let said = home.run(&install, 1);
    let said = text(&[said.stdout, said.stderr].concat());
    assert!(said.contains("installed 2 file(s)"), "{said}");
    assert!(
        said.contains("https://www.curseforge.com/minecraft/x/closed/files/102"),
        "{said}"
    );
    let mods = home.path("game/mods");
    assert_eq!(std::fs::read(mods.join("free-2.jar")).unwrap(), b"free 2");
    assert_eq!(std::fs::read(mods.join("extra-1.jar")).unwrap(), b"extra 1");
    assert!(!mods.join("closed-1.jar").exists());
    let seen = home.site.seen();
    assert!(!seen.iter().any(|p| p.contains("closed-1")), "{seen:?}");

    // Quilt runs mods of Fabric
    let quilt = [
        "curseforge",
        "install",
        "free",
        "--deps",
        "--loader=quilt",
        "--game-version=1.21.1",
        "--game-path=quilt",
    ];
    let said = text(&home.run(&quilt, 1).stdout);
    assert!(said.contains("installed 2 file(s)"), "{said}");
    assert!(home.path("quilt/mods/extra-1.jar").exists());

    let browser = home.path("browser");
    std::fs::write(browser.join("closed-1 (1).jar"), b"closed 1").unwrap();
    let from = format!("--downloads={}", browser.display());
    home.run(
        &[
            "curseforge",
            "install",
            "closed",
            "--game-path",
            "game",
            &from,
        ],
        0,
    );
    assert_eq!(
        std::fs::read(mods.join("closed-1.jar")).unwrap(),
        b"closed 1"
    );
    assert!(browser.join("closed-1 (1).jar").exists());

    let error = home.run(&["curseforge", "install", "free", "--downloads=nowhere"], 1);
    assert!(text(&error.stderr).contains("nowhere is not a directory"));
    let error = home.run(
        &["curseforge", "install", "free", "extra", "--file", "104"],
        1,
    );
    assert!(text(&error.stderr).contains("one project"));
    let old = [
        "curseforge",
        "install",
        "--file",
        "101",
        "free",
        "--install-dir",
        "old",
    ];
    home.run(&old, 0);
    assert!(home.path("old/free-1.jar").exists());

    // A name that would turn the text after it around
    home.site.data.lock().unwrap().files[2]["fileName"] = "extra\u{202e}.jar".into();
    let odd = ["curseforge", "install", "extra", "--install-dir", "odd"];
    let said = text(&home.run(&odd, 0).stdout);
    assert!(said.contains("extra.jar"), "{said}");
}

#[test]
fn a_modpack_is_made_finished_upgraded_and_repaired() {
    let mut home = Home::with_mods();
    home.site.project(9, 4471, "fun-pack", true);
    let packs = [
        (
            901,
            home.pack("1.0", "fabric-0.16.0", &[(1, 101), (2, 102), (3, 103)]),
        ),
        (
            902,
            home.pack("2.0", "fabric-0.16.0", &[(1, 104), (2, 102), (3, 103)]),
        ),
    ];
    home.site.file(104, 1, "free-2.jar", b"free 2", &[]);
    home.site.file(901, 9, "Fun-1.0.zip", &packs[0].1, &[]);
    std::fs::write(home.path("fun.zip"), &packs[0].1).unwrap();
    let page = "https://www.curseforge.com/minecraft/x/closed/files/102";

    let shown = text(
        &home
            .run(&["instance", "install", "fun.zip", "--check"], 0)
            .stdout,
    );
    assert!(shown.contains(page), "{shown}");
    let shown = home.json(&["instance", "install", "fun.zip", "--check", "--json"], 0);
    assert_eq!(shown["blocked"][0]["file_name"], "closed-1.jar");
    assert!(!home.path("instances/Fun").exists());

    let install = [
        "instance",
        "install",
        "--curseforge",
        "fun-pack",
        "--name",
        "my fun",
    ];
    let made = home.run(&install, 0);
    let said = text(&made.stderr);
    assert!(said.contains(page), "{said}");
    let repair = format!("`rml instance repair {} --downloads`", quoted("my fun"));
    assert!(said.contains(&repair), "{said}");
    let mods = home.path("instances/my fun/mods");
    assert!(mods.join("free-1.jar").exists() && !mods.join("closed-1.jar").exists());
    assert!(mods.join("extra-1.jar.disabled").exists());

    let list = text(&home.run(&["instance", "list"], 0).stdout);
    assert!(list.contains("unfinished, 1 for a browser"), "{list}");
    let show = text(&home.run(&["instance", "show", "my fun"], 0).stdout);
    assert!(show.contains(&repair), "{show}");
    let show = home.json(&["instance", "show", "my fun", "--json"], 0);
    assert_eq!(show["awaited_files"], 1);

    for key in [None, Some(KEY)] {
        home.key = key;
        let look = home.run(&["instance", "repair", "my fun", "--check"], 0);
        assert!(!text(&look.stdout).contains("nothing to"), "{look:?}");
        assert!(text(&look.stderr).contains("lacks files"), "{look:?}");
    }

    let from = format!("--downloads={}", home.path("browser").display());
    let finish = ["instance", "repair", "my fun", "--yes", &from];
    let still = text(&home.run(&finish, 1).stderr);
    assert!(still.contains("lacks files"), "{still}");
    std::fs::write(home.path("browser/closed-1.jar"), b"other").unwrap();
    std::fs::write(home.path("browser/renamed.jar"), b"closed 1").unwrap();
    home.run(&finish, 0);
    assert_eq!(
        std::fs::read(mods.join("closed-1.jar")).unwrap(),
        b"closed 1"
    );
    let show = home.json(&["instance", "show", "my fun", "--json"], 0);
    assert!(show["awaited_files"].is_null(), "{show}");
    let left = std::fs::read_dir(home.path("browser")).unwrap().count();
    assert_eq!(left, 2);

    let upgrade = ["instance", "upgrade", "my fun", "--yes"];
    let none = text(&home.run(&upgrade, 0).stdout);
    assert!(none.contains("there is no newer release"), "{none}");
    std::fs::write(home.path("fun-2.zip"), &packs[1].1).unwrap();
    home.site.data.lock().unwrap().fail = Some(500);
    let file = ["instance", "upgrade", "my fun", "fun-2.zip", "--yes"];
    let error = text(&home.run(&file, 1).stderr);
    assert!(error.contains("500: some page"), "{error}");
    home.site.data.lock().unwrap().fail = None;
    home.site.file(902, 9, "Fun-2.0.zip", &packs[1].1, &[]);
    home.run(&upgrade, 0);
    assert!(mods.join("free-2.jar").exists() && !mods.join("free-1.jar").exists());
    assert!(mods.join("closed-1.jar").exists());

    std::fs::remove_file(mods.join("free-2.jar")).unwrap();
    home.run(&["instance", "repair", "my fun", "--yes"], 0);
    assert!(mods.join("free-2.jar").exists());
    // The terms of CurseForge forbid keeping what it answers
    let record = home.path("instances/my fun/rml-pack.json");
    let record = std::fs::read_to_string(record).unwrap();
    assert!(
        !record.contains("someone") && !record.contains("key-of"),
        "{record}"
    );
    assert_eq!(std::fs::read_dir(home.path("temp")).unwrap().count(), 0);
}

#[test]
fn names_cannot_turn_the_text_around() {
    let home = Home::with_mods();
    home.site.project(9, 4471, "fun-pack", true);
    let pack = pack("1.0", "fabric-0.16.0", &[(1, 101)]);
    home.site.file(901, 9, "Fun-1.0.zip", &pack, &[]);
    let run = |args: &[&str]| {
        let done = home.run(args, 0);
        let said = text(&[done.stdout, done.stderr].concat());
        assert!(!said.contains('\u{202e}'), "{args:?} {said:?}");
        said
    };
    let install = ["instance", "install", "--curseforge", "fun-pack", "--name"];
    let made = run(&[&install[..], &["\u{202e}fun"]].concat());
    assert!(made.contains("created 'fun'"), "{made}");
    let list = run(&["instance", "list"]);
    assert!(list.contains("fun\tMinecraft 1.21.1"), "{list}");

    run(&[&install[..], &["other"]].concat());
    let settings = home.path("instances/other/rml.json");
    let turned = std::fs::read_to_string(&settings).unwrap();
    let turned = turned.replace("1.21.1", "\u{202e}1.21.1");
    std::fs::write(settings, turned).unwrap();
    let none = run(&["instance", "upgrade", "other", "--yes"]);
    assert!(none.contains("for Minecraft 1.21.1"), "{none}");
}

#[test]
fn a_file_that_is_gone_is_not_waited_for() {
    let home = Home::with_mods();
    let pack = home.pack("1.0", "fabric-0.16.0", &[(1, 101), (2, 102), (3, 103)]);
    std::fs::write(home.path("fun.zip"), pack).unwrap();
    home.run(&["instance", "install", "fun.zip", "--name", "fun"], 0);
    home.site
        .data
        .lock()
        .unwrap()
        .files
        .retain(|f| f["id"] != 102);

    let said = "does not wait for the files left out";
    let look = home.run(&["instance", "repair", "fun", "--check"], 0);
    let look = text(&look.stdout);
    assert!(look.contains("file 102") && !look.contains(said), "{look}");
    let done = text(&home.run(&["instance", "repair", "fun", "-y"], 0).stdout);
    assert!(done.contains(said), "{done}");
    let show = home.json(&["instance", "show", "fun", "--json"], 0);
    assert!(show["awaited_files"].is_null(), "{show}");
}

#[test]
fn a_modpack_for_a_browser_says_what_to_do_next() {
    let home = Home::with_mods();
    home.site.project(9, 4471, "fun-pack", false);
    let pack = |version| home.pack(version, "fabric-0.16.0", &[(1, 101), (3, 103)]);
    let packs = [pack("1.0"), pack("2.0")];
    home.site.file(901, 9, "Fun-1.0.zip", &packs[0], &[]);
    let from = format!("--downloads={}", home.path("browser").display());
    let refused = |args: &[&str], again: &str| {
        let error = text(&home.run(args, 1).stderr);
        assert!(error.contains("/fun-pack/files/90"), "{error}");
        assert!(error.contains(&format!("run `rml {again}`")), "{error}");
    };
    let name = quoted("my fun");

    refused(
        &["instance", "install", "--curseforge", "--check", "--", "9"],
        "instance install --curseforge --check --downloads -- 9",
    );
    let install = [
        "instance",
        "install",
        "--curseforge",
        "fun-pack",
        "--name",
        "my fun",
    ];
    let again = format!("instance install --curseforge fun-pack --name {name}");
    refused(&install, &format!("{again} --downloads"));
    let install = [&install[..], &[&from]].concat();
    refused(&install, &format!("{again} {}", quoted(&from)));
    std::fs::write(home.path("browser/a.zip"), &packs[0]).unwrap();
    home.run(&install, 0);

    home.site.file(902, 9, "Fun-2.0.zip", &packs[1], &[]);
    let upgrade = ["instance", "upgrade", "my fun", "-y"];
    let again = format!("instance upgrade {name} -y --downloads");
    refused(&upgrade, &again);
    std::fs::write(home.path("browser/b.zip"), &packs[1]).unwrap();
    home.run(&[&upgrade[..], &[&from]].concat(), 0);
    assert_eq!(std::fs::read_dir(home.path("temp")).unwrap().count(), 0);
}

#[test]
#[cfg(all(feature = "server", feature = "resman-plugins"))]
fn servers_have_no_files_for_a_browser() {
    let home = Home::with_mods();
    let upgrade = |kind| ["resman", kind, "upgrade", "--server=my", "--all"];
    for (kind, code) in [("mods", 1), ("plugins", 2)] {
        // There is no such server, which is found out later
        let unknown = text(&home.run(&upgrade(kind), 1).stderr);
        assert!(!unknown.contains("--downloads"), "{unknown}");
        for downloads in ["--downloads", "--downloads=nowhere"] {
            let refused = home.run(&[&upgrade(kind)[..], &[downloads]].concat(), code);
            let refused = text(&refused.stderr);
            assert!(refused.contains("--downloads"), "{refused}");
        }
    }
    assert!(home.site.seen().is_empty());
}

#[test]
fn bad_packs_make_no_instance() {
    let home = Home::with_mods();
    let old = home.pack("1", "liteloader-1.12.2", &[(1, 101)]);
    std::fs::write(home.path("a.zip"), old).unwrap();
    let error = text(&home.run(&["instance", "install", "a.zip"], 1).stderr);
    assert!(error.contains("liteloader"), "{error}");

    home.site.data.lock().unwrap().files[0]["hashes"][0]["value"] = "0".repeat(40).into();
    let pack = home.pack("1", "fabric-0.16.0", &[(1, 101), (3, 103)]);
    std::fs::write(home.path("a.zip"), pack).unwrap();
    home.run(&["instance", "install", "a.zip"], 1);
    home.site.project(9, 6, "a-mod", true);
    let error = home.run(&["instance", "install", "--curseforge", "a-mod"], 1);
    assert!(text(&error.stderr).contains("not a modpack"), "{error:?}");
    let left = std::fs::read_dir(home.path("instances"));
    assert_eq!(left.map_or(0, Iterator::count), 0);
}

#[test]
fn mods_of_an_instance_come_from_curseforge_when_modrinth_lacks_them() {
    let mut home = Home::with_mods();
    let create = [
        "instance",
        "create",
        "fun",
        "--version",
        "1.21.1",
        "--fabric",
        "0.16.0",
    ];
    home.run(&create, 0);
    // Real mods, or they are not looked into
    let jar = |id: &str, version: &str| {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("fabric.mod.json", options).unwrap();
        let about = json!({"schemaVersion": 1, "id": id, "version": version, "name": id});
        zip.write_all(about.to_string().as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    };
    home.site.file(111, 1, "free-3.jar", &jar("free", "3"), &[]);
    let address = home.site.data.lock().unwrap().files[3]["downloadUrl"].take();
    let gone = format!("{}/\u{1b}[2Jgone", home.site.base);
    home.site.data.lock().unwrap().files[3]["downloadUrl"] = gone.into();
    {
        let mut data = home.site.data.lock().unwrap();
        data.contents
            .insert("/modrinth/version_files".into(), b"{}".to_vec());
        data.contents
            .insert("/modrinth/version_files/update".into(), b"{}".to_vec());
    }
    let install = [
        "curseforge",
        "install",
        "free",
        "--instance",
        "fun",
        "--yes",
    ];
    let error = text(&home.run(&install, 1).stderr);
    assert!(error.contains("404"), "{error}");
    home.site.data.lock().unwrap().files[3]["downloadUrl"] = address;
    let done = text(&home.run(&install, 0).stdout);
    assert!(
        done.contains("free-3.jar") && done.contains("from CurseForge"),
        "{done}"
    );
    let mods = home.path("instances/fun/mods");
    assert!(mods.join("free-3.jar").exists());

    home.site.file(112, 1, "free-4.jar", &jar("free", "4"), &[]);
    let upgrade = ["resman", "mods", "upgrade", "fun", "--all", "--yes"];
    home.key = None;
    let without = text(&home.run(&upgrade, 0).stdout);
    assert!(
        !without.contains("CurseForge") && !without.contains("free-4"),
        "{without}"
    );
    home.key = Some(KEY);
    let plan = home.json(
        &["resman", "mods", "upgrade", "fun", "--check", "--json"],
        0,
    );
    assert_eq!(plan["upgrades"][0]["source"], "curseforge", "{plan}");
    let done = text(&home.run(&upgrade, 0).stdout);
    assert!(done.contains("free-4.jar (v112) from CurseForge"), "{done}");
    assert!(mods.join("free-4.jar").exists() && !mods.join("free-3.jar").exists());

    home.site.data.lock().unwrap().projects[0]["allowModDistribution"] = json!(false);
    let fifth = jar("free", "5");
    home.site.file(113, 1, "free-5.jar", &fifth, &[]);
    let page = "https://www.curseforge.com/minecraft/x/free/files/113";
    let waits = text(&home.run(&upgrade, 0).stdout);
    assert!(waits.contains(page), "{waits}");
    let install = [
        "curseforge",
        "install",
        "free",
        "--file=113",
        "--instance=fun",
        "--yes",
    ];
    let waits = text(&home.run(&install, 1).stdout);
    assert!(waits.contains(page), "{waits}");
    std::fs::write(home.path("browser/x.jar"), &fifth).unwrap();
    let from = format!("--downloads={}", home.path("browser").display());
    home.run(&[&upgrade[..], &[&from]].concat(), 0);
    assert!(mods.join("free-5.jar").exists() && !mods.join("free-4.jar").exists());
}
