//! The downloads against a small web server on this computer, which breaks
//! the connection when told to.
use super::*;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
};

fn crc(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}
/// A ZIP of files, deflated.
fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut table) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(data).unwrap();
        let z = z.finish().unwrap();
        let mut common = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
        common.extend(crc(data).to_le_bytes());
        common.extend((z.len() as u32).to_le_bytes());
        common.extend((data.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        table.extend(b"PK\x01\x02\x14\0");
        table.extend(&common);
        table.extend([0; 10]);
        table.extend((out.len() as u32).to_le_bytes());
        table.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(z);
    }
    let at = out.len() as u32;
    out.extend(&table);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((table.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}
fn sha(data: &[u8]) -> String {
    hash(&mut &data[..], &mut |_| true).unwrap()
}
/// Files by path; the requests seen. A path in `cut` breaks off half way the
/// first time.
struct Server {
    port: u16,
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    seen: Arc<Mutex<Vec<String>>>,
    cut: Arc<Mutex<BTreeSet<String>>>,
}
impl Server {
    fn new() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Self {
            port: l.local_addr().unwrap().port(),
            files: Default::default(),
            seen: Default::default(),
            cut: Default::default(),
        };
        let (files, seen, cut) = (s.files.clone(), s.seen.clone(), s.cut.clone());
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let mut r = BufReader::new(c.try_clone().unwrap());
                let (mut path, mut from) = (String::new(), None);
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    if let Some(rest) = line.strip_prefix("GET ") {
                        path = rest.split(' ').next().unwrap().into();
                    }
                    if let Some(v) = line.strip_prefix("Range: bytes=") {
                        from = v.trim().trim_end_matches('-').parse::<usize>().ok();
                    }
                }
                seen.lock().unwrap().push(format!("{path} {}", from.unwrap_or(0)));
                if let Some(to) = path.strip_prefix("/moved") {
                    let _ = write!(c, "HTTP/1.1 302 Found\r\nLocation: {to}\r\n\r\n");
                    continue;
                }
                if path.contains("busy") {
                    let _ = write!(c, "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 3600\r\n\r\n");
                    continue;
                }
                let Some(data) = files.lock().unwrap().get(&path).cloned() else {
                    let _ = write!(c, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    continue;
                };
                let start = from.unwrap_or(0);
                let body = &data[start..];
                let head = match from {
                    Some(f) => format!(
                        "206 Partial Content\r\nContent-Range: bytes {f}-{}/{}",
                        data.len() - 1,
                        data.len()
                    ),
                    None => "200 OK".into(),
                };
                let _ = write!(c, "HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", body.len());
                let whole = !cut.lock().unwrap().remove(&path);
                let _ = c.write_all(if whole { body } else { &body[..body.len() / 2] });
            }
        });
        s
    }
    fn put(&self, path: &str, data: Vec<u8>) {
        self.files.lock().unwrap().insert(path.into(), data);
    }
}
struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("retzar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ReTzar.dat"), b"x").unwrap();
        Self(dir)
    }
    fn service(&self, server: &Server) -> Arc<Downloads> {
        let list = format!("{{\"catalogo\":\"http://127.0.0.1:{}/catalogo.json\"}}", server.port);
        std::fs::write(self.0.join(FILE), list).unwrap();
        Downloads::new(&self.0, &self.0.join("ReTzar.dat"))
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn part(url: &str, data: &[u8]) -> serde_json::Value {
    serde_json::json!({"url": url, "size": data.len(), "sha256": sha(data)})
}
fn mod_item(version: &str, zip: &[u8]) -> serde_json::Value {
    serde_json::json!({"id": "trees", "kind": "graphics", "name": {"es": "Árboles", "en": "Trees"},
        "version": version, "files": [part("moved/trees.zip", zip)], "places": ["mods/trees"]})
}
fn list(items: Vec<serde_json::Value>) -> Vec<u8> {
    serde_json::json!({"format": 1, "items": items}).to_string().into()
}
fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..600 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{what}");
}
fn noise(n: usize) -> Vec<u8> {
    let mut x = 7u32;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 24) as u8
        })
        .collect()
}

#[test]
fn a_mod_is_downloaded_taken_up_again_updated_and_removed() {
    let (server, place) = (Server::new(), Place::new("descargas"));
    let picture = noise(400_000);
    let zip = zipped(&[
        ("ReTzar/mods/trees/mod.ini", b"[trees]\nscale=0.5\n"),
        ("ReTzar/mods/trees/a.png", &picture),
    ]);
    server.put("/trees.zip", zip.clone());
    server.put("/catalogo.json", list(vec![mod_item("1", &zip)]));
    server.cut.lock().unwrap().insert("/trees.zip".into());
    let d = place.service(&server);
    d.refresh();
    until("the list", || matches!(d.state().load, Load::Ready));
    until("standing", || !d.state().standing.is_empty());
    assert_eq!(d.state().standing("trees"), Standing::Absent);
    d.start("trees");
    until("installed", || d.state().standing("trees") == Standing::Ready);
    assert!(d.state().errors.is_empty());
    let there = place.0.join("mods/trees");
    assert_eq!(std::fs::read(there.join("a.png")).unwrap(), picture);
    assert!(!place.0.join(PARTS).exists());
    // The second time it asked only for what it lacked.
    let seen = server.seen.lock().unwrap().clone();
    let asked: Vec<_> = seen.iter().filter(|s| s.starts_with("/trees")).collect();
    assert_eq!(asked.len(), 2, "{seen:?}");
    let from: usize = asked[1].split(' ').nth(1).unwrap().parse().unwrap();
    assert!(from > 0 && from <= zip.len() / 2, "{from}");

    // Another version replaces it whole.
    let next = zipped(&[("mods/trees/mod.ini", b"[trees]\nscale=0.6\n")]);
    server.put("/trees.zip", next.clone());
    server.put("/catalogo.json", list(vec![mod_item("2", &next)]));
    d.lock().loaded = None;
    d.lock().load = Load::Failed(String::new());
    d.refresh();
    until("outdated", || d.state().standing("trees") == Standing::Outdated);
    d.start("trees");
    until("updated", || d.state().standing("trees") == Standing::Ready);
    assert!(!there.join("a.png").exists() && there.join("mod.ini").exists());

    d.remove("trees").unwrap();
    assert!(!there.exists());
    assert_eq!(d.state().standing("trees"), Standing::Absent);
}

#[test]
fn what_is_wrong_or_not_ours_stays_out() {
    let (server, place) = (Server::new(), Place::new("descargas-mal"));
    let good = zipped(&[("mods/trees/mod.ini", b"[trees]\n")]);
    let mut items = vec![mod_item("1", &good)];
    // Damaged on its way.
    let mut bad = good.clone();
    bad[40] ^= 1;
    server.put("/trees.zip", bad);
    // Archives that reach out of their folder, or bring a program.
    let mut n = 0;
    let mut hostile = |name: &str| {
        let zip = zipped(&[("mods/x/mod.ini", b""), (name, b"x")]);
        let id = format!("hostile{n}");
        n += 1;
        server.put(&format!("/{id}.zip"), zip.clone());
        items.push(serde_json::json!({"id": id, "kind": "interface", "name": "x", "version": "1",
            "files": [part(&format!("{id}.zip"), &zip)], "places": ["mods/x"]}));
    };
    for name in [
        "mods/x/../../settings.png",
        "/mods/x/a.png",
        "mods/x/a.exe",
        "mods/other/a.png",
        "mods/x\\..\\a.png",
        "mods/xa.png",
    ] {
        hostile(name);
    }
    // Items the list itself may not have.
    for places in [["../x"], ["saves/x"], ["mods/.."], ["mods/x/y"], ["mods/con"]] {
        items.push(serde_json::json!({"id": "never", "kind": "graphics", "name": "x",
            "version": "1", "files": [part("x.zip", b"x")], "places": places}));
    }
    items.push(serde_json::json!({"id": "future", "kind": "voices", "places": ["x"]}));
    server.put("/catalogo.json", list(items));
    let d = place.service(&server);
    d.refresh();
    until("the list", || !d.state().standing.is_empty());
    assert_eq!(d.state().items.len(), 7);
    let ids: Vec<String> = d.state().items.iter().map(|i| i.id.clone()).collect();
    ids.iter().for_each(|i| d.start(i));
    until("all refused", || {
        let s = d.state();
        s.job.is_none() && s.waiting.is_empty() && s.errors.len() == 7
    });
    assert!(!place.0.join("mods").exists() && !place.0.join("settings.png").exists());
    // A folder of the player's is not written over.
    std::fs::create_dir_all(place.0.join("mods/trees")).unwrap();
    server.put("/trees.zip", good);
    d.look();
    assert_eq!(d.state().standing("trees"), Standing::ByHand);
    d.start("trees");
    until("refused", || d.state().errors.get("trees").is_some_and(|e| e.contains("mods/trees")));
    d.remove("trees").unwrap();
    assert!(place.0.join("mods/trees").exists());
}

#[test]
fn the_game_brings_only_what_changes() {
    let (server, place) = (Server::new(), Place::new("actualizacion"));
    let program = place.0.join("Juego");
    std::fs::write(&program, b"old").unwrap();
    std::fs::create_dir_all(place.0.join("Musica")).unwrap();
    std::fs::write(place.0.join("Musica/a.ogg"), b"same").unwrap();
    let release = |more: Option<&str>| {
        let mut files = Vec::new();
        for (path, data) in [("ReTzar.exe", &b"new"[..]), ("Musica/a.ogg", b"same"), ("CAMBIOS.txt", b"list")]
            .into_iter()
            .chain(more.map(|m| (m, &b"bad"[..])))
        {
            let zip = zipped(&[(path, data)]);
            let url = format!("{}.zip", files.len());
            server.put(&format!("/{url}"), zip.clone());
            files.push(serde_json::json!({"path": path, "sha256": sha(data), "zip": part(&url, &zip)}));
        }
        let game = serde_json::json!({std::env::consts::OS: {"build": 5, "files": files}});
        let all = serde_json::json!({"format": 1, "items": [], "game": game});
        server.put("/catalogo.json", all.to_string().into());
    };
    let d = place.service(&server);
    for hostile in ["ReTzar.dat", "settings.json", "../x.txt", "saves/a.sav"] {
        release(Some(hostile));
        assert!(d.renew(&program, 4).is_err(), "{hostile}");
    }
    assert_eq!(std::fs::read(&program).unwrap(), b"old");
    release(None);
    assert!(!d.renew(&program, 5).unwrap());
    assert_eq!((d.newer(5), d.newer(4)), (None, Some(5)));
    assert_eq!(std::fs::read(&program).unwrap(), b"old");
    server.seen.lock().unwrap().clear();
    assert!(d.renew(&program, 4).unwrap());
    assert_eq!(std::fs::read(&program).unwrap(), b"new");
    assert_eq!(std::fs::read(place.0.join("CAMBIOS.txt")).unwrap(), b"list");
    assert_eq!(std::fs::read(place.0.join("Juego.retzar-anterior")).unwrap(), b"old");
    assert!(!server.seen.lock().unwrap().iter().any(|s| s.starts_with("/1.zip")));
}

#[test]
fn the_list_moves_and_is_found_again() {
    let (old, new, place) = (Server::new(), Server::new(), Place::new("descargas-mudanza"));
    let address = |s: &Server| format!("http://127.0.0.1:{}/catalogo.json", s.port);
    let zip = zipped(&[("mods/trees/mod.ini", b"[trees]\n")]);
    let list = |version: &str, at: &[String]| -> Vec<u8> {
        let mut item = mod_item(version, &zip);
        item["files"][0]["url"] = "trees.zip".into();
        serde_json::json!({"format": 1, "items": [item], "direcciones": at}).to_string().into()
    };
    let told = [address(&new), address(&old), "http://far.example/x".into(), "x".into()];
    old.put("/catalogo.json", list("1", &told));
    let d = place.service(&old);
    let version = |d: &Downloads| {
        let (list, _) = d.list().unwrap();
        read_list(&list).unwrap()[0].version.clone()
    };
    assert_eq!(version(&d), "1");
    // Only what may be used is remembered.
    assert_eq!(moved_to(&place.0), told[..2]);

    // The first address closes: the list and its files come from the other.
    old.files.lock().unwrap().clear();
    new.put("/catalogo.json", list("2", &[]));
    new.put("/trees.zip", zip.clone());
    assert_eq!(version(&d), "2");
    d.refresh();
    until("the list", || !d.state().standing.is_empty());
    d.start("trees");
    until("installed", || d.state().standing("trees") == Standing::Ready);

    // What an old copy says does not take the place of what is known, and a
    // broken list is passed over.
    old.put("/catalogo.json", b"<html>".to_vec());
    new.put("/catalogo.json", list("3", &[address(&old)]));
    assert_eq!(version(&d), "3");
    assert_eq!(moved_to(&place.0), told[..2]);

    // Without a word of its own the game asks where it was told first.
    std::fs::remove_file(place.0.join(FILE)).unwrap();
    assert_eq!(version(&d), "3");
    // The first address said that the list goes back to the old one.
    assert_eq!(moved_to(&place.0), [address(&old)]);
    let all = Source::all(&place.0).unwrap();
    assert_eq!(all.len(), 1 + LISTS.len());
}

#[test]
fn a_busy_server_is_asked_only_once() {
    let (server, place) = (Server::new(), Place::new("descargas-ocupado"));
    let mut item = mod_item("1", b"zip");
    item["files"][0]["url"] = "busy.zip".into();
    server.put("/catalogo.json", list(vec![item]));
    let d = place.service(&server);
    d.refresh();
    until("the list", || !d.state().standing.is_empty());
    d.start("trees");
    until("told", || d.state().errors.contains_key("trees"));
    let seen = server.seen.lock().unwrap().clone();
    assert_eq!(seen.iter().filter(|s| s.contains("busy")).count(), 1, "{seen:?}");
}

#[test]
#[cfg(unix)]
fn a_closed_folder_is_told() {
    use std::os::unix::fs::PermissionsExt;
    let (server, place) = (Server::new(), Place::new("carpeta-cerrada"));
    let folder = place.0.join("Programas");
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("Juego");
    std::fs::write(&program, b"old").unwrap();
    let zip = zipped(&[("ReTzar.exe", b"new")]);
    server.put("/0.zip", zip.clone());
    let files = [serde_json::json!({"path": "ReTzar.exe", "sha256": sha(b"new"), "zip": part("0.zip", &zip)})];
    let game = serde_json::json!({std::env::consts::OS: {"build": 5, "files": files}});
    let all = serde_json::json!({"format": 1, "items": [], "game": game});
    server.put("/catalogo.json", all.to_string().into());
    let d = place.service(&server);
    let close = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    close(0o555);
    // Nothing is closed to an administrator.
    let closed = std::fs::write(folder.join("x"), b"x").is_err();
    let done = d.renew(&program, 4);
    close(0o755);
    if closed {
        assert!(done.unwrap_err().is::<update::Denied>());
        assert_eq!(std::fs::read(&program).unwrap(), b"old");
        assert!(d.renew(&program, 4).unwrap());
    }
    assert_eq!(std::fs::read(&program).unwrap(), b"new");
}

#[test]
fn a_replaced_file_in_use_keeps_its_name() {
    let (server, place) = (Server::new(), Place::new("copia-en-uso"));
    let program = place.0.join("Juego");
    std::fs::write(&program, b"old").unwrap();
    // A folder there, like a program that runs, cannot be taken away.
    std::fs::create_dir_all(place.0.join("Juego.retzar-anterior/x")).unwrap();
    let zip = zipped(&[("ReTzar.exe", b"new")]);
    server.put("/0.zip", zip.clone());
    let files = [serde_json::json!({"path": "ReTzar.exe", "sha256": sha(b"new"), "zip": part("0.zip", &zip)})];
    let game = serde_json::json!({std::env::consts::OS: {"build": 5, "files": files}});
    let all = serde_json::json!({"format": 1, "items": [], "game": game});
    server.put("/catalogo.json", all.to_string().into());
    assert!(place.service(&server).renew(&program, 4).unwrap());
    assert_eq!(std::fs::read(place.0.join("Juego.2.retzar-anterior")).unwrap(), b"old");
    for (now, first) in [
        ("/a/ReTzar.2.retzar-anterior", "/a/ReTzar"),
        ("/a/ReTzar.exe.retzar-anterior", "/a/ReTzar.exe"),
        ("/a/ReTzar.2", "/a/ReTzar.2"),
    ] {
        assert_eq!(update::first_name(now), first);
    }
}
