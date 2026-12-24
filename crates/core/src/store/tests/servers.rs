//! Servers that were played on, and joining them again.

use flate2::{Compression, write::GzEncoder};

use super::*;
use crate::{
    Destination,
    nbt::tests::{named, text},
};

/// The game's list of servers.
pub(super) fn list(servers: &[(&str, &str, bool)]) -> Vec<u8> {
    let entries: Vec<u8> = servers
        .iter()
        .flat_map(|(name, ip, hidden)| {
            [
                named(8, "name", &text(name)),
                named(8, "ip", &text(ip)),
                named(8, "icon", &text("aWNvbg==")),
                named(1, "hidden", &[u8::from(*hidden)]),
                vec![0],
            ]
            .concat()
        })
        .collect();
    let count = (servers.len() as u32).to_be_bytes();
    let servers = [&[10][..], &count, &entries].concat();
    named(10, "", &[named(9, "servers", &servers), vec![0]].concat())
}

fn join(host: &str, port: u16, clock: &str) -> String {
    format!("[{clock}] [Render thread/INFO]: Connecting to {host}, {port}\n")
}

impl World {
    fn old_log(&self, pack: &Pack, name: &str, log: &str) {
        let mut zip = GzEncoder::new(Vec::new(), Compression::fast());
        zip.write_all(log.as_bytes()).unwrap();
        self.write(pack, &format!("logs/{name}"), zip.finish().unwrap());
    }
}

#[tokio::test]
async fn lists_the_servers_that_were_played_on_first() {
    let w = World::new().await;
    let pack = w.pack().await;
    assert_eq!(w.store.servers(&pack.id).unwrap(), []);

    let servers = [
        ("Never played", "new.example.net", false),
        ("§aFriends", "Friends.example.net:25570", false),
        ("Minecraft Server", "direct.example.net", true),
        ("Trick", "--demo", false),
    ];
    w.write(&pack, "servers.dat", list(&servers));
    let log = [
        join("direct.example.net", 25565, "10:00:00"),
        join("192.168.1.9", 51234, "10:30:00"),
        join("gone.example.net", 25565, "09:00:00"),
    ];
    w.old_log(&pack, "2020-01-02-1.log.gz", &log.concat());
    let log = join("friends.example.net.", 25570, "10:00:00");
    w.old_log(&pack, "2020-01-03-1.log.gz", &log);

    let found = w.store.servers(&pack.id).unwrap();
    let names: Vec<_> = found.iter().map(|s| s.name.as_str()).collect();
    let expected = [
        "Friends",
        "direct.example.net",
        "gone.example.net",
        "Never played",
    ];
    assert_eq!(names, expected);
    assert_eq!(found[0].address, "friends.example.net:25570");
    assert_eq!(found[0].icon.as_deref(), Some("aWNvbg=="));
    let day = found[0].last_played.unwrap() - found[1].last_played.unwrap();
    assert_eq!(day, 24 * 60 * 60);
    assert_eq!(found[3].last_played, None);

    // The home page has every pack's, but only those that were played on.
    let other = w.pack().await;
    w.write(
        &other,
        "logs/latest.log",
        join("now.example.net", 25565, "10:00:00").as_bytes(),
    );
    let recent = w.store.recent_servers().unwrap();
    assert_eq!(recent.len(), 4);
    assert_eq!(recent[0].pack_id, other.id);
    assert_eq!(recent[1].server, found[0]);

    w.write(&pack, "servers.dat", b"damaged");
    assert_eq!(w.store.servers(&pack.id).unwrap().len(), 3);
}

#[tokio::test]
async fn joins_a_server_once() {
    let w = World::new().await;
    let pack = w.pack().await;
    let own = "fabric-loader-0.16.14-1.21.1";
    w.get(
        "/versions/loader/1.21.1/0.16.14/profile/json",
        json!({ "id": own, "inheritsFrom": "1.21.1", "arguments": { "game": [] } }),
    )
    .await;
    let (folder, launcher) = w.launcher();
    let entries = || {
        let list = fs::read(folder.join("launcher_profiles.json")).unwrap();
        serde_json::from_slice::<Value>(&list).unwrap()["profiles"].clone()
    };
    let game = w.store.game_folder(&pack.id).unwrap();
    let options = w.store.launch_options(&pack.id).unwrap();
    let key = format!("modwright-{}", pack.id);

    for (name, address) in [("One", "one.example.net"), ("Two", "two.example.net:7")] {
        let to = Destination::Server(address.parse().unwrap());
        let joining = launcher.add_joining(&w.api, &pack, &game, &options, name, &to);
        assert_eq!(joining.await.unwrap(), format!("My pack: {name}"));
        let entries = entries();
        assert_eq!(entries.as_object().unwrap().len(), 2);
        let (mine, joins) = (&entries[&key], &entries["modwright-join"]);
        assert_eq!(mine["lastVersionId"], own);
        assert_eq!(mine["name"], "My pack");
        assert_eq!(joins["name"], format!("My pack: {name}"));
        assert_eq!(joins["gameDir"], mine["gameDir"]);
        assert_eq!(joins["javaArgs"], mine["javaArgs"]);
        assert!(joins["lastUsed"].as_str() > mine["lastUsed"].as_str());

        let version = joins["lastVersionId"].as_str().unwrap();
        let file = folder.join(format!("versions/{version}/{version}.json"));
        let version: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        assert_eq!(version["inheritsFrom"], "1.21.1");
        let expected = json!(["--quickPlayMultiplayer", address]);
        assert_eq!(version["arguments"]["game"], expected);
    }

    // Deleting another pack leaves it, and playing normally takes it away.
    launcher.remove("another").unwrap();
    assert!(entries().get("modwright-join").is_some());
    w.play(&launcher, &pack).await.unwrap();
    assert!(entries().get("modwright-join").is_none());
    assert_eq!(entries()[&key]["lastVersionId"], own);

    let to = Destination::World("New World".into());
    let joining = launcher.add_joining(&w.api, &pack, &game, &options, "One", &to);
    joining.await.unwrap();
    let version = format!("versions/{own}-join/{own}-join.json");
    let version = fs::read(folder.join(version)).unwrap();
    let version: Value = serde_json::from_slice(&version).unwrap();
    let expected = json!(["--quickPlaySingleplayer", "New World"]);
    assert_eq!(version["arguments"]["game"], expected);
    launcher.remove(&pack.id).unwrap();
    assert_eq!(entries(), json!({}));
}

#[tokio::test]
async fn adds_changes_and_removes_servers() {
    let w = World::new().await;
    let pack = w.pack().await;
    let id = &pack.id;
    let save = |old: Option<&str>, name: &str, address: &str| {
        w.store
            .save_server(id, old, name, address)
            .map_err(|e| e.to_string())
    };
    let remove = |address: &str| w.store.remove_server(id, address).unwrap();
    let names = || -> Vec<_> {
        let all = w.store.servers(id).unwrap().into_iter();
        all.map(|s| (s.name, s.address)).collect()
    };
    let pair = |name: &str, address: &str| (name.to_owned(), address.to_owned());

    save(None, " Friends ", "Play.example.net:25565").unwrap();
    save(None, "", "two.example.net:7").unwrap();
    let both = [
        pair("Friends", "play.example.net"),
        pair("two.example.net:7", "two.example.net:7"),
    ];
    assert_eq!(names(), both);
    assert!(save(None, "Again", "play.example.net").is_err());
    let clash = save(Some("two.example.net:7"), "Two", "play.example.net");
    assert!(clash.unwrap_err().contains("already"));
    assert!(save(None, "Odd", "not an address").is_err());
    remove("two.example.net:7");
    assert_eq!(names(), both[..1]);

    // What the game wrote stays, except for what changes.
    let servers = [
        ("§aHome", "home.example.net", false),
        ("Minecraft Server", "direct.example.net", true),
    ];
    w.write(&pack, "servers.dat", list(&servers));
    save(Some("home.example.net"), "Home", "home.example.net").unwrap();
    assert_eq!(
        fs::read(w.file(&pack, "servers.dat")).unwrap().len(),
        list(&servers).len() - "\u{1}\0\u{6}hidden\0".len(),
        "only the mark that it is hidden is gone"
    );
    save(Some("home.example.net"), "New home", "new.example.net").unwrap();
    let all = w.store.servers(id).unwrap();
    assert_eq!((all[0].name.as_str(), &all[0].icon), ("New home", &None));
    // One that was joined without adding it gets a name.
    save(Some("direct.example.net"), "Direct", "direct.example.net").unwrap();
    assert_eq!(names()[1], pair("Direct", "direct.example.net"));

    // One that only the logs know goes away until it is played on again.
    let log = |clock| join("logs.example.net", 25565, clock);
    w.old_log(&pack, "2020-01-02-1.log.gz", &log("10:00:00"));
    assert_eq!(names().len(), 3);
    save(Some("logs.example.net"), "Logs", "logs.example.net").unwrap();
    assert_eq!(names()[0], pair("Logs", "logs.example.net"));
    remove("logs.example.net");
    assert_eq!(names().len(), 2);
    let later = "2099-01-02-1.log.gz";
    w.old_log(&pack, later, &log("10:00:00"));
    assert_eq!(names().len(), 3);

    w.write(&pack, "servers.dat", b"damaged");
    assert!(save(None, "New", "new.example.net").is_err());
    assert_eq!(fs::read(w.file(&pack, "servers.dat")).unwrap(), b"damaged");
}
