fn main() {
    // Two rewind marks, rasterized at build time for the EXE, taskbar and tray.
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for d in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        16384,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(d.to_le_bytes());
    }
    for y in 0..64 {
        for x in 0..64 {
            let mut a = 0;
            let mut mark = 0;
            for i in 0..4 {
                for j in 0..4 {
                    let u = x as f32 + (i as f32 + 0.5) / 4.;
                    let v = (y as f32 + (j as f32 + 0.5) / 4. - 32.).abs();
                    if ((u - 32.).abs() - 17.).max(0.).powi(2) + (v - 17.).max(0.).powi(2) <= 225. {
                        a += 1;
                        if [31., 50.]
                            .iter()
                            .any(|&r| u <= r && u >= r - 20. + v * 1.22 && v < 16.)
                        {
                            mark += 1;
                        }
                    }
                }
            }
            for c in [45 + y / 2, 124 + y, 255] {
                ico.push((c - (c - 18) * mark / 16) as u8);
            }
            ico.push((a * 255 / 16) as u8);
        }
    }
    ico.resize(ico.len() + 512, 0);
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("rewin.ico");
    std::fs::write(&path, ico).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "Rewin")
        .set("FileDescription", "Rewin")
        .compile()
        .unwrap();
}
