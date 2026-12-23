use anyhow::{Result, ensure};
use rewin_social::*;
use std::{
    env, fs,
    io::{self, Read},
    net::UdpSocket,
    path::PathBuf,
};
use tiny_http::{Method, Request, Response, Server};

fn serve(mut req: Request, root: &std::path::Path, key: &str) -> Result<()> {
    if req.method() != &Method::Post
        || req.url() != "/v1"
        || !req
            .headers()
            .iter()
            .any(|h| h.field.equiv("X-Rewin-Invite") && h.value.as_str() == key)
    {
        req.respond(Response::empty(403))?;
        return Ok(());
    }
    let result = (|| -> Result<_> {
        let mut reader = req.as_reader();
        let q: Query = decode(&mut reader, 128 * 1024)?;
        Store::open(root)?.apply(&q, reader)
    })();
    let (answer, file) = result.unwrap_or_else(|e| {
        eprintln!("İstek tamamlanamadı: {e}");
        let msg = if e.is::<rusqlite::Error>() || e.is::<io::Error>() {
            "İşlem tamamlanamadı. Akışı yenile.".to_owned()
        } else {
            e.to_string()
        };
        (
            Board {
                error: Some(msg),
                ..Default::default()
            },
            None,
        )
    });
    let buf = encode(&answer)?;
    let len = buf.len() + answer.video_size as usize;
    let stream = io::Cursor::new(buf).chain(
        file.into_iter()
            .next()
            .map(|f| Box::new(f) as Box<dyn Read + Send>)
            .unwrap_or_else(|| Box::new(io::empty())),
    );
    req.respond(Response::new(200.into(), vec![], stream, Some(len), None))?;
    Ok(())
}
fn main() -> Result<()> {
    let root = env::var_os("REWIN_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Rewin-Ag")
        });
    let lan = env::args().any(|x| x == "--lan");
    let bind = if lan {
        "0.0.0.0:39421"
    } else {
        "127.0.0.1:39421"
    };
    fs::create_dir_all(&root)?;
    let path = root.join("invite.txt");
    if !path.exists() {
        fs::write(&path, &secret()[..32])?;
    }
    let key = fs::read_to_string(path)?.trim().to_owned();
    ensure!(
        key.len() == 32 && key.bytes().all(|c| c.is_ascii_hexdigit()),
        "Davet kodu geçersiz."
    );
    Store::open(&root)?;
    let server = Server::http(bind).map_err(|e| anyhow::anyhow!("{e}"))?;
    println!(
        "Rewin • Topluluk sunucusu\nVeriler: {}\nBu PC: http://127.0.0.1:39421#{key}",
        root.display()
    );
    if lan {
        let ip = UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| {
                s.connect("192.0.2.1:80")?;
                s.local_addr()
            })
            .map(|a| a.ip().to_string())
            .unwrap_or("BİLGİSAYARIN-IP-ADRESİ".to_owned());
        println!(
            "Güvenilen özel ağ daveti: http://{ip}:39421#{key}\nBu bağlantı topluluktaki videolara erişim sağlar. HTTP şifreli değildir."
        );
    } else {
        println!("Yalnız bu bilgisayarda çalışıyor. Özel ağ için --lan seçeneğini kullan.");
    }
    println!("Durdurmak için Ctrl+C.");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for req in server.incoming_requests() {
                    if let Err(e) = serve(req, &root, &key) {
                        eprintln!("{e}");
                    }
                }
            });
        }
    });
    Ok(())
}
