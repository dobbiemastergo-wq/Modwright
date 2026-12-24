//! Only to find out what Windows does. Not to be merged.
use std::{fs, path::Path, process::Command};

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| format!("<{e}>"))
}

fn set(p: &Path, on: bool) {
    let mut x = fs::metadata(p).unwrap().permissions();
    x.set_readonly(on);
    fs::set_permissions(p, x).unwrap();
}

#[test]
fn what_windows_does() {
    let mut out = Vec::new();
    for ro in [false, true] {
        let ways: [(&str, &str); 6] = [
            (
                "shell copy",
                "$s=New-Object -ComObject Shell.Application; $s.NameSpace('{D}\\a').CopyHere('{D}\\new\\m.jar', 1556); Start-Sleep 2",
            ),
            (
                "shell move",
                "$s=New-Object -ComObject Shell.Application; $s.NameSpace('{D}\\a').MoveHere('{D}\\new\\m.jar', 1556); Start-Sleep 2",
            ),
            ("Copy-Item", "Copy-Item '{D}\\new\\m.jar' '{D}\\a\\m.jar'"),
            (
                "Copy-Item -Force",
                "Copy-Item -Force '{D}\\new\\m.jar' '{D}\\a\\m.jar'",
            ),
            (
                "cmd copy",
                "cmd /c copy /y '{D}\\new\\m.jar' '{D}\\a\\m.jar'",
            ),
            ("write", "[IO.File]::WriteAllText('{D}\\a\\m.jar','new!!')"),
        ];
        for (name, script) in ways {
            let t = tempfile::tempdir().unwrap();
            for f in ["a", "b", "new"] {
                fs::create_dir(t.path().join(f)).unwrap();
            }
            let (a, b) = (t.path().join("a/m.jar"), t.path().join("b/m.jar"));
            fs::write(&b, "old").unwrap();
            fs::hard_link(&b, &a).unwrap();
            fs::write(t.path().join("new/m.jar"), "new!!").unwrap();
            if ro {
                set(&b, true);
            }
            let script = script.replace("{D}", &t.path().display().to_string());
            let r = Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .output()
                .unwrap();
            let e = String::from_utf8_lossy(&r.stderr);
            out.push(format!(
                "ro={ro} {name}: a={} b={} b_ro={} err={}",
                read(&a),
                read(&b),
                fs::metadata(&b).unwrap().permissions().readonly(),
                e.lines().next().unwrap_or("")
            ));
        }
    }
    let t = tempfile::tempdir().unwrap();
    let f = |n: &str| t.path().join(n);
    for n in ["r", "d", "over", "tr"] {
        fs::write(f(n), "x").unwrap();
        set(&f(n), true);
    }
    fs::write(f("src"), "y").unwrap();
    out.push(format!("rename of ro: {:?}", fs::rename(f("r"), f("r2"))));
    out.push(format!("remove ro: {:?}", fs::remove_file(f("d"))));
    out.push(format!(
        "rename over ro: {:?}",
        fs::rename(f("src"), f("over"))
    ));
    out.push(format!("trash ro: {:?}", trash::delete(f("tr"))));
    fs::create_dir(f("dir")).unwrap();
    fs::write(f("dir").join("x"), "x").unwrap();
    set(&f("dir").join("x"), true);
    out.push(format!(
        "remove_dir_all with ro: {:?}",
        fs::remove_dir_all(f("dir"))
    ));
    panic!("\n{}", out.join("\n"));
}
