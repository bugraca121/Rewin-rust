use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub const MAX_VIDEO: u64 = 512 * 1024 * 1024;
pub const PREVIEW: usize = 160 * 90 * 3;
pub const PAGE: usize = 4;
pub const COMMENTS: usize = 5;
pub fn secret() -> String {
    rand::random::<[u8; 32]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value))
}
pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let body = serde_json::to_vec(value)?;
    let mut bytes = (body.len() as u32).to_le_bytes().to_vec();
    bytes.extend(body);
    Ok(bytes)
}
pub fn decode<T: DeserializeOwned>(mut reader: impl Read, max: usize) -> Result<T> {
    let mut size = [0; 4];
    reader.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    ensure!(n <= max, "Yanıt çok büyük.");
    let mut buf = vec![0; n];
    reader.read_exact(&mut buf)?;
    Ok(serde_json::from_slice(&buf)?)
}
#[derive(Default, Debug, Copy, Clone, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    All,
    Following,
    Mine,
    User(i64),
    Thread(i64),
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum Op {
    #[default]
    Read,
    Rename(String),
    Publish {
        title: String,
        preview: String,
        ms: u64,
        markers: Vec<(u64, u32)>,
        size: u64,
    },
    Play(i64),
    Like(i64),
    Follow(i64),
    Comment(i64, String),
    Delete(i64),
    RemoveComment(i64),
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Query {
    pub token: String,
    pub tab: Tab,
    pub page: usize,
    pub op: Op,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub posts: i64,
    pub followers: i64,
    pub following: i64,
    pub followed: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Post {
    #[serde(default)]
    pub youtube_id: Option<String>,
    pub id: i64,
    pub user: i64,
    pub name: String,
    pub title: String,
    pub preview: String,
    pub likes: i64,
    pub liked: bool,
    pub replies: i64,
    pub ms: u64,
    pub created: i64,
    pub markers: Vec<(u64, u32)>,
    pub size: u64,
}
#[derive(Serialize, Deserialize)]
pub struct Comment {
    pub id: i64,
    pub user: i64,
    pub name: String,
    pub text: String,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Board {
    pub me: Profile,
    pub profile: Profile,
    pub posts: Vec<Post>,
    pub comments: Vec<Comment>,
    pub more: bool,
    pub video_size: u64,
    pub error: Option<String>,
}
fn clean(s: &str, max: usize) -> Result<&str> {
    let s = s.trim();
    ensure!(
        !s.is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control),
        "Metin boş veya çok uzun."
    );
    Ok(s)
}
pub fn copy_video(mut from: impl Read, path: &Path, size: u64) -> Result<()> {
    ensure!(
        (32..=MAX_VIDEO).contains(&size),
        "Klip en fazla 512 MB olabilir."
    );
    let mut header = [0; 12];
    from.read_exact(&mut header)?;
    ensure!(&header[4..8] == b"ftyp", "MP4 okunamadı.");
    let mut dst = File::create_new(path)?;
    let res = (|| -> Result<()> {
        dst.write_all(&header)?;
        let n = io::copy(&mut from.take(size - 12), &mut dst)?;
        ensure!(n == size - 12, "Aktarım yarım kaldı.");
        dst.sync_data()?;
        Ok(())
    })();
    drop(dst);
    if res.is_err() {
        let _ = fs::remove_file(path);
    }
    res
}
pub struct Store {
    db: Connection,
    root: PathBuf,
}
impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        let db = Connection::open(root.join("community.sqlite3"))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY,token TEXT UNIQUE NOT NULL,name TEXT UNIQUE NOT NULL);
        CREATE TABLE IF NOT EXISTS posts(id INTEGER PRIMARY KEY AUTOINCREMENT,user INTEGER REFERENCES users,title TEXT NOT NULL,
        file TEXT UNIQUE NOT NULL,preview TEXT NOT NULL,ms INTEGER NOT NULL,markers TEXT NOT NULL,size INTEGER NOT NULL,created INTEGER DEFAULT (unixepoch()));
        CREATE TABLE IF NOT EXISTS likes(post INTEGER REFERENCES posts ON DELETE CASCADE,user INTEGER REFERENCES users, PRIMARY KEY(post,user));
        CREATE TABLE IF NOT EXISTS follows(user INTEGER REFERENCES users,other INTEGER REFERENCES users,PRIMARY KEY(user,other));
        CREATE TABLE IF NOT EXISTS comments(id INTEGER PRIMARY KEY AUTOINCREMENT,post INTEGER REFERENCES posts ON DELETE CASCADE,user INTEGER REFERENCES users,body TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS by_author ON posts(user,id);
        CREATE INDEX IF NOT EXISTS by_post ON comments(post,id);")?;
        Ok(Self {
            db,
            root: root.to_owned(),
        })
    }
    fn profile(&self, me: i64, user: i64) -> Result<Profile> {
        Ok(self.db.query_row(
            "SELECT name,(SELECT count(*) FROM posts WHERE user=?1),
        (SELECT count(*) FROM follows WHERE other=?1),(SELECT count(*) FROM follows WHERE user=?1),
        EXISTS(SELECT 1 FROM follows WHERE user=?2 AND other=?1) FROM users WHERE id=?1",
            params![user, me],
            |r| {
                Ok(Profile {
                    id: user,
                    name: r.get(0)?,
                    posts: r.get(1)?,
                    followers: r.get(2)?,
                    following: r.get(3)?,
                    followed: r.get(4)?,
                })
            },
        )?)
    }
    pub fn apply(&mut self, q: &Query, mut input: impl Read) -> Result<(Board, Option<File>)> {
        ensure!(
            q.token.len() == 64
                && q.token.bytes().all(|c| c.is_ascii_hexdigit())
                && q.page <= 100000,
            "Geçersiz istek."
        );
        let token = digest(&q.token);
        let db = &self.db;
        db.execute(
            "INSERT OR IGNORE INTO users(token,name) VALUES(?1,?2)",
            params![token, format!("Oyuncu-{}", &token[..10])],
        )?;
        let me: i64 = db.query_row("SELECT id FROM users WHERE token=?1", [token], |r| r.get(0))?;
        let mut video = None;
        let mut board = Board::default();
        match &q.op {
            Op::Read => {}
            Op::Rename(name) => {
                let name = clean(name, 22)?;
                ensure!(
                    name.chars()
                        .all(|c| c.is_alphanumeric() || "_-.".contains(c)),
                    "Adında harf, sayı, nokta, alt çizgi veya tire kullan."
                );
                ensure!(
                    db.execute(
                        "UPDATE OR IGNORE users SET name=?1 WHERE id=?2",
                        params![name, me]
                    )? == 1,
                    "Bu ad kullanılıyor."
                );
            }
            Op::Publish {
                title,
                preview,
                ms,
                markers,
                size,
            } => {
                let title = clean(title, 64)?;
                ensure!(
                    (1..=86400000).contains(ms)
                        && markers.len() <= 512
                        && markers.iter().all(|(t, n)| t < ms && (1..=64).contains(n)),
                    "Klip bilgisi geçersiz."
                );
                ensure!(
                    STANDARD.decode(preview)?.len() == PREVIEW,
                    "Kapak yüklenemedi."
                );
                let name = format!("{}.mp4", secret());
                let path = self.root.join(&name);
                copy_video(&mut input, &path, *size)?;
                if let Err(err)=db.execute("INSERT INTO posts(user,title,file,preview,ms,markers,size) VALUES(?,?,?,?,?,?,?)",params![me,title,name,preview,ms,serde_json::to_string(markers)?,size]){
                    let _=fs::remove_file(path);return Err(err.into())
                }
            }
            Op::Play(id) => {
                let (name, size): (String, u64) =
                    db.query_row("SELECT file,size FROM posts WHERE id=?", [id], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })?;
                video = Some(File::open(self.root.join(name))?);
                board.video_size = size;
                return Ok((board, video));
            }
            Op::Like(id) => {
                let tx = self.db.transaction()?;
                if tx.execute("DELETE FROM likes WHERE post=? AND user=?", params![id, me])? == 0 {
                    tx.execute("INSERT INTO likes VALUES(?,?)", params![id, me])?;
                }
                tx.commit()?;
            }
            Op::Follow(id) => {
                ensure!(*id != me, "Kendini takip edemezsin.");
                let tx = self.db.transaction()?;
                if tx.execute(
                    "DELETE FROM follows WHERE user=? AND other=?",
                    params![me, id],
                )? == 0
                {
                    tx.execute("INSERT INTO follows VALUES(?,?)", params![me, id])?;
                }
                tx.commit()?;
            }
            Op::Comment(id, body) => {
                db.execute(
                    "INSERT INTO comments(post,user,body) VALUES(?,?,?)",
                    params![id, me, clean(body, 120)?],
                )?;
            }
            Op::Delete(id) => {
                let file: Option<String> = db
                    .query_row(
                        "DELETE FROM posts WHERE id=? AND user=? RETURNING file",
                        params![id, me],
                        |r| r.get(0),
                    )
                    .optional()?;
                let path = self
                    .root
                    .join(file.context("Yalnız kendi paylaşımını kaldırabilirsin.")?);
                fs::remove_file(path)?;
            }
            Op::RemoveComment(id) => {
                ensure!(db.execute("DELETE FROM comments WHERE id=?1 AND (user=?2 OR post IN (SELECT id FROM posts WHERE user=?2))",params![id,me])?==1,"Bu yorumu silemezsin.");
            }
        }
        board.me = self.profile(me, me)?;
        board.profile = match q.tab {
            Tab::User(id) => self.profile(me, id)?,
            _ => board.me.clone(),
        };
        let (filter, value) = match q.tab {
            Tab::All => ("1", 0),
            Tab::Following => ("p.user IN (SELECT other FROM follows WHERE user=?1)", 0),
            Tab::Mine => ("p.user=?2", me),
            Tab::User(id) => ("p.user=?2", id),
            Tab::Thread(id) => ("p.id=?2", id),
        };
        let db = &self.db;
        let thread = matches!(q.tab, Tab::Thread(_));
        let mut stmt=db.prepare(&format!("SELECT p.id,u.id,u.name,p.title,p.preview,
            (SELECT count(*) FROM likes WHERE post=p.id), EXISTS(SELECT 1 FROM likes WHERE post=p.id AND user=?1),
            (SELECT count(*) FROM comments WHERE post=p.id),p.ms,p.created,p.markers,p.size
            FROM posts p JOIN users u ON u.id=p.user WHERE {filter} ORDER BY p.id DESC LIMIT ?3 OFFSET ?4"))?;
        let mut rows = stmt.query(params![
            me,
            value,
            PAGE + 1,
            if thread { 0 } else { q.page * PAGE }
        ])?;
        while let Some(r) = rows.next()? {
            if board.posts.len() == PAGE {
                board.more = true;
                break;
            }
            board.posts.push(Post {
                youtube_id: None,
                id: r.get(0)?,
                user: r.get(1)?,
                name: r.get(2)?,
                title: r.get(3)?,
                preview: r.get(4)?,
                likes: r.get(5)?,
                liked: r.get(6)?,
                replies: r.get(7)?,
                ms: r.get(8)?,
                created: r.get(9)?,
                markers: serde_json::from_str(&r.get::<_, String>(10)?)?,
                size: r.get(11)?,
            });
        }
        if let Tab::Thread(id) = q.tab {
            ensure!(!board.posts.is_empty(), "Bu paylaşım kaldırıldı.");
            let mut comments=db.prepare("SELECT c.id,u.id,u.name,c.body FROM comments c JOIN users u ON c.user=u.id WHERE c.post=? ORDER BY c.id DESC LIMIT ? OFFSET ?")?;
            let mut rows = comments.query(params![id, COMMENTS + 1, q.page * COMMENTS])?;
            while let Some(r) = rows.next()? {
                if board.comments.len() == COMMENTS {
                    board.more = true;
                    break;
                }
                board.comments.push(Comment {
                    id: r.get(0)?,
                    user: r.get(1)?,
                    name: r.get(2)?,
                    text: r.get(3)?,
                });
            }
        }
        Ok((board, video))
    }
}
