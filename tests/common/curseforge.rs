//! A server in place of CurseForge, for the tests of the commands and of the window.

// Each of them uses only a part of it
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use rmlib::extra::curseforge::fingerprint;
use rmlib::extra::modrinth::hash::sha1_bytes;
use serde_json::{Value, json};

pub const KEY: &str = "$2a$10$key-of-a-test";

#[derive(Default)]
pub struct Data {
    pub projects: Vec<Value>,
    pub files: Vec<Value>,
    pub contents: HashMap<String, Vec<u8>>,
    pub fail: Option<u16>,
    seen: Vec<String>,
}

pub struct Site {
    pub base: String,
    pub data: Arc<Mutex<Data>>,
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
    pub fn start() -> Self {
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

    pub fn project(&self, id: u32, class: u32, slug: &str, launchers: bool) {
        self.data.lock().unwrap().projects.push(json!({
            "id": id, "classId": class, "slug": slug, "name": format!("Pro\u{1b}[2Jject {slug}"),
            "summary": "About it", "downloadCount": 5, "authors": [{"name": "someone"}],
            "links": {"websiteUrl": format!("https://www.curseforge.com/minecraft/x/{slug}")},
            "allowModDistribution": launchers, "latestFilesIndexes": [],
        }));
    }

    pub fn file(&self, id: u32, project: u32, name: &str, content: &[u8], needs: &[u32]) {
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

    pub fn seen(&self) -> Vec<String> {
        std::mem::take(&mut self.data.lock().unwrap().seen)
    }
}

/// A pack with one mod of each project; the last one is optional. It may have no loader.
pub fn pack(version: &str, loader: &str, files: &[(u32, u32)]) -> Vec<u8> {
    let files: Vec<Value> = files
        .iter()
        .enumerate()
        .map(|(at, (project, file))| {
            let required = at + 1 < files.len();
            json!({"projectID": project, "fileID": file, "required": required})
        })
        .collect();
    let loader = (!loader.is_empty()).then(|| json!({"id": loader, "primary": true}));
    let loaders: Vec<Value> = loader.into_iter().collect();
    let manifest = json!({
        "manifestType": "minecraftModpack", "manifestVersion": 1, "name": "Fun",
        "version": version, "author": "x", "overrides": "overrides", "files": files,
        "minecraft": {"version": "1.21.1", "modLoaders": loaders},
    });
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("manifest.json", options).unwrap();
    zip.write_all(manifest.to_string().as_bytes()).unwrap();
    zip.start_file("overrides/config/a.txt", options).unwrap();
    zip.write_all(version.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}
