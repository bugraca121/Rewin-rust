use anyhow::{Result, ensure};
use rewin_social::*;
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
};
struct Fixture {
    dir: PathBuf,
    server: Child,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
#[ignore = "Run after cargo build --workspace --release, with FFmpeg and a free local server port"]
fn community() -> Result<()> {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_rewin"));
    let dir = std::env::temp_dir().join(format!("rewin-test-{}", secret()));
    fs::create_dir(&dir)?;
    let data = dir.join("db");
    let server = Command::new(exe.with_file_name("Rewin-Ag.exe"))
        .env("REWIN_DATA", &data)
        .creation_flags(0x08000000)
        .stdout(Stdio::null())
        .spawn()?;
    let mut f = Fixture {
        dir: dir.clone(),
        server,
    };
    let video = dir.join("Test klibi.mp4");
    ensure!(
        Command::new("ffmpeg")
            .creation_flags(0x08000000)
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=24",
                "-t",
                "7",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-g",
                "24"
            ])
            .arg(&video)
            .status()?
            .success()
    );
    fs::create_dir(dir.join(".rewin"))?;
    fs::write(
        dir.join(".rewin/Test klibi.mp4.json"),
        r#"[{"ms":1234,"count":2,"kind":"cs2"}]"#,
    )?;
    ensure!(f.server.try_wait()?.is_none(), "Server not running");
    let link = format!(
        "http://127.0.0.1:39421#{}",
        fs::read_to_string(data.join("invite.txt"))?
    );
    let request = |user: &str, link: &str, tab: Tab, op: Op| -> Result<Board> {
        let home = dir.join(user);
        let root = home.join("Rewin/social");
        fs::create_dir_all(&root)?;
        let mut proc = Command::new(&exe)
            .arg("--social-worker")
            .env("LOCALAPPDATA", &home)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .spawn()?;
        let source = matches!(op, Op::Publish { .. }).then_some(&video);
        let body = serde_json::json!({"query":Query{op,tab,..Default::default()},"source":source,"link":link});
        proc.stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(&body)?)?;
        ensure!(proc.wait()?.success(), "Worker failed");
        let board: Board = serde_json::from_slice(&fs::read(root.join("result.json"))?)?;
        if let Some(e) = board.error {
            anyhow::bail!("{e}")
        }
        Ok(board)
    };
    let publish = || Op::Publish {
        title: "İki eleme".into(),
        size: 0,
        ms: 0,
        preview: String::new(),
        markers: vec![],
    };
    let local = request("A", "", Tab::Mine, publish())?;
    assert_eq!(local.posts[0].markers, [(1234, 2)]);
    assert!(request("B", &link, Tab::All, Op::Read)?.posts.is_empty());
    let alice = request("A", &link, Tab::Mine, Op::Rename("Ada".into()))?
        .me
        .id;
    let first = request("A", &link, Tab::All, publish())?;
    let id = first.posts[0].id;
    assert_eq!(first.posts[0].markers, [(1234, 2)]);
    let thread = Tab::Thread(id);
    let bob = request("B", &link, Tab::All, Op::Rename("Can".into()))?
        .me
        .id;
    assert_ne!(alice, bob);
    let following = request("B", &link, Tab::Following, Op::Follow(alice))?;
    assert_eq!(following.posts[0].name, "Ada");
    assert!(request("B", &link, thread, Op::Like(id))?.posts[0].liked);
    request("B", &link, thread, Op::Comment(id, "Çok iyi!".into()))?;
    let detail = request("A", &link, thread, Op::Read)?;
    assert_eq!(detail.comments[0].name, "Can");
    assert_eq!(detail.posts[0].likes, 1);
    assert_eq!(detail.me.followers, 1);
    assert!(request("B", &link, thread, Op::Delete(id)).is_err());
    request("B", &link, thread, Op::Play(id))?;
    assert_eq!(
        fs::read(dir.join("B/Rewin/social/watch.mp4"))?,
        fs::read(&video)?
    );
    assert!(
        request("A", &link, Tab::All, Op::Delete(id))?
            .posts
            .is_empty()
    );
    assert!(request("B", &link, Tab::All, Op::Read)?.posts.is_empty());
    assert!(video.exists());
    assert!(
        request(
            "A",
            &format!("http://127.0.0.1:39421#{}", &secret()[..32]),
            Tab::All,
            Op::Read
        )
        .is_err()
    );
    Ok(())
}
