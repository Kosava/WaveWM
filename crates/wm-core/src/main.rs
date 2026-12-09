// crates/wm-core/src/main.rs

//! WaveWM — entry point.

#[macro_use]
extern crate wm_i18n;

mod wm;
mod state;
mod keys;
mod autostart;
mod workspaces;
mod errors;
mod switcher;
mod runner;
mod ewmh;
mod appearance;
mod xsettings;
mod weather;
mod osd;
mod defaults;
mod logcap;
mod signals;
mod check;
mod ctl;
use wm_ui as ui;
mod shot;
mod wallpaper;
mod screen;

const USAGE: &str = "\
WaveWM — X11 window manager

Usage: wavewm [OPTION]

  (no option)       run the window manager
  --check-config    check config.toml, appearance.toml and themes (writes nothing, needs no X server);
                    exit code 0 = fine, 1 = errors
  --ctl ACTION ID   control a window (minimize, maximize, above, sticky, close, desktop N);
                    used by the title bar right-click menu
  --shot MODE       take a screenshot: full, window or area (select with the mouse); [--delay N] [--out FILE]
  --record MODE     record the screen (needs ffmpeg); the same call again stops the recording
  --weather [CITY]  print the weather (Open-Meteo, needs curl) for the configured city or CITY
  --weather-info    where the location comes from (source|city|lat|lon|units), no network
  --launch ROLE [--print]
                    start the default application: terminal, browser, files
                    (--print only prints the command)
  --wallpaper next|current|list|set IMAGE
                    next wallpaper, current pictures, folder categories, use this picture now
  --screen blank|saver|status
                    blank the screen now, try the screensaver, show settings and idle time
  --migrate         move old LinuxWM settings to WaveWM (done automatically on start)
  --language-code [TAG]
                    the WaveWM language for a locale tag (sr_RS.UTF-8@latin → sr@latin, de_AT → de);
                    exit code 1 if it is not translated. Without TAG: list the available codes
  -V, --version     print the version
  -h, --help        this help

Logging: RUST_LOG=debug wavewm (default: info). Language: WAVEWM_LANG=<code> (see --language-code).";

fn main() -> anyhow::Result<()> {
    wallpaper::tune_allocator();   // veliki baferi pozadine se vraćaju sistemu (vidi wallpaper.rs)
    // Stari LinuxWM folderi → WaveWM (jednom; posle toga ne radi ništa)
    let migrated = wm_config::migrate::migrate_from_linuxwm();
    wm_i18n::init();   // jezik: WAVEWM_LANG > appearance.toml > /etc/xdg > LANG (ponovo pri svakom reloadu)
    // Opcije komandne linije obrađuju se pre svega ostalog: ne treba ni logger ni X server.
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        match arg.as_str() {
            "-V" | "--version" => {
                println!("wavewm {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--check-config" => std::process::exit(check::run()),
            // za instalere (wavewm-set-default-language): ista pravila kao pri pokretanju, bez X servera
            "--language-code" => std::process::exit(match args.next() {
                Some(tag) => match wm_i18n::normalize(&tag) {
                    Some(code) => { println!("{code}"); 0 }
                    None => 1,
                },
                None => {
                    for (code, name) in wm_i18n::LANGUAGES {
                        println!("{code}\t{name}");
                    }
                    0
                }
            }),
            "--migrate" => {
                // migracija je već urađena na početku main(); ovde se samo javi šta je preneto
                for (old, new) in &migrated {
                    println!("{} → {}", old.display(), new.display());
                }
                return Ok(());
            }
            "--shot" => std::process::exit(shot::run_shot(&args.collect::<Vec<_>>())),
            "--record" => std::process::exit(shot::run_record(&args.collect::<Vec<_>>())),
            "--ctl" => std::process::exit(ctl::run(&args.collect::<Vec<_>>())),
            "--weather" => std::process::exit(weather::cli(&args.collect::<Vec<_>>())),
            "--weather-info" => std::process::exit(weather::cli_info()),
            "--launch" => std::process::exit(defaults::cli(&args.collect::<Vec<_>>())),
            "--wallpaper" => std::process::exit(wallpaper::cli(&args.collect::<Vec<_>>())),
            "--screen" => std::process::exit(screen::cli(&args.collect::<Vec<_>>())),
            other => {
                eprintln!("wavewm: nepoznata opcija '{other}'\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }

    // Logger: RUST_LOG=debug wavewm za verbose ispis
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();
    for (old, new) in &migrated {
        log::info!("Migrated from LinuxWM: {} → {}", old.display(), new.display());
    }

    log::info!("WaveWM starting...");
    logcap::start();

    // Učitaj config i teme
    let config_loader = wm_config::ConfigLoader::load()?;
    let theme_loader  = wm_theme::ThemeLoader::load();
    let theme_name    = &config_loader.config.theme.name;
    let mut theme     = theme_loader.get(theme_name).clone();
    appearance::apply_theme_overrides(&mut theme, &config_loader.config.appearance);
    appearance::merge_cursor_resources(&config_loader.config.appearance.cursor);
    defaults::export_terminal(&config_loader.config.appearance.apps.terminal);
    appearance::apply_fonts_and_toolkits(&config_loader.config.appearance);

    log::info!("Theme: {} ({})", theme.display_name, theme_name);
    log::info!(
        "Workspaces: {} ({})",
        config_loader.config.workspaces.count,
        config_loader.config.workspaces.names.join(", ")
    );

    let appearance_cfg = config_loader.config.appearance.clone();
    let autostart_apps = appearance::without_other_polkit_agents(appearance::without_other_notifiers(
        appearance::autostart_apps(&config_loader.config.autostart.apps, &appearance_cfg), &appearance_cfg.notifications),
        &appearance_cfg.polkit);

    // WM prvo preuzme root i objavi EWMH, tek onda se pokreću panel i ostali.
    // WavePanel pri startu provjerava da li WM objavljuje _NET_CLIENT_LIST;
    // ako to još nije tu, taskbar mu ostaje isključen do sljedećeg pokretanja.
    let mut wm = wm::WindowManager::new(config_loader.config, theme)?;
    signals::spawn();
    appearance::apply_desktop(&appearance_cfg);
    // wavewm-session ponovo pokreće WM poslije pada: programi iz autostarta (panel, dunst…) već rade
    if std::env::var_os("WAVEWM_RESTARTED").is_some() {
        log::info!("Restarted after a crash — skipping autostart");
    } else {
        autostart::run(&autostart_apps);
    }
    wm.run()
}
