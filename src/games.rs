use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::WAIT_TIMEOUT,
    System::Threading::*,
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

pub struct Game {
    pub name: String,
    pub pid: u32,
    handle: OwnedHandle,
}

fn identify(path: &Path, custom: &[String]) -> Option<String> {
    let exe = path.file_name()?.to_str()?.to_ascii_lowercase();
    let title = match exe.as_str() {
        "cs2.exe" => "CS2",
        "csgo.exe" => "CSGO",
        "valorant-win64-shipping.exe" => "Valorant",
        "fortniteclient-win64-shipping.exe" => "Fortnite",
        "league of legends.exe" => "League of Legends",
        "rocketleague.exe" => "Rocket League",
        "gta5.exe" | "gta5_enhanced.exe" => "GTA V",
        "gtaiv.exe" => "GTA IV",
        "rdr2.exe" => "Red Dead Redemption 2",
        "dota2.exe" => "Dota 2",
        "r5apex.exe" | "r5apex_dx12.exe" => "Apex Legends",
        "tslgame.exe" => "PUBG",
        "overwatch.exe" => "Overwatch",
        "rainbowsix.exe" | "rainbowsix_dx11.exe" => "Rainbow Six Siege",
        "cod.exe" | "cod22-cod.exe" => "Call of Duty",
        "rustclient.exe" => "Rust",
        "eldenring.exe" => "Elden Ring",
        "cyberpunk2077.exe" => "Cyberpunk 2077",
        "forzahorizon5.exe" => "Forza Horizon 5",
        "minecraft.windows.exe" => "Minecraft",
        "javaw.exe" if path.to_string_lossy().to_lowercase().contains("minecraft") => "Minecraft",
        "robloxplayerbeta.exe" => "Roblox",
        "beamng.drive.x64.exe" => "BeamNG.drive",
        "payday2_win32_release.exe" => "PAYDAY 2",
        "left4dead2.exe" => "Left 4 Dead 2",
        "gmod.exe" => "Garrys Mod",
        "ultrakill.exe" => "ULTRAKILL",
        "buckshot roulette.exe" => "Buckshot Roulette",
        "fear2.exe" => "FEAR 2",
        "sbox.exe" => "sbox",
        "deadbydaylight-win64-shipping.exe" => "Dead by Daylight",
        "marvel-win64-shipping.exe" => "Marvel Rivals",
        "bf6.exe" => "Battlefield 6",
        "bf2042.exe" => "Battlefield 2042",
        "hoi4.exe" => "Hearts of Iron IV",
        "destiny2.exe" => "Destiny 2",
        "helldivers2.exe" => "Helldivers 2",
        "eurotrucks2.exe" => "Euro Truck Simulator 2",
        "aces.exe" => "War Thunder",
        "repo.exe" => "REPO",
        "lethal company.exe" => "Lethal Company",
        "geometrydash.exe" => "Geometry Dash",
        "terraria.exe" => "Terraria",
        "osu!.exe" => "osu!",
        "brawlhalla.exe" => "Brawlhalla",
        "witcher3.exe" => "The Witcher 3",
        "palworld-win64-shipping.exe" => "Palworld",
        other if other.starts_with("fivem") && other.ends_with("gtaprocess.exe") => "FiveM",
        _ if custom.iter().any(|x| x.eq_ignore_ascii_case(&exe)) => path.file_stem()?.to_str()?,
        _ => return None,
    };
    Some(
        title
            .chars()
            .filter(|c| c.is_alphanumeric() || " ._-!".contains(*c))
            .take(44)
            .collect(),
    )
}
pub fn foreground() -> u32 {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid
    }
}
impl Game {
    pub fn running(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }
    pub fn detect(pid: u32, custom: &[String]) -> Option<Self> {
        unsafe {
            let raw = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            );
            if raw.is_null() {
                return None;
            }
            let handle = OwnedHandle::from_raw_handle(raw);
            let mut path = [0u16; 2048];
            let mut size = path.len() as u32;
            if QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut size) == 0 {
                return None;
            }
            let path = PathBuf::from(String::from_utf16_lossy(&path[..size as usize]));
            Some(Self {
                name: identify(&path, custom)?,
                handle,
                pid,
            })
        }
    }
}

#[test]
fn names() {
    assert_eq!(identify(Path::new("CS2.EXE"), &[]).as_deref(), Some("CS2"));
    assert_eq!(identify(Path::new("steam.exe"), &[]), None);
    assert_eq!(
        identify(Path::new("Custom.exe"), &["custom.exe".into()]).as_deref(),
        Some("Custom")
    );
}
