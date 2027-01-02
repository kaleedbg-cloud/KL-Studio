//! AAP (Audio Plugins for Android) plugin apps: the list SETTINGS shows, installing one from its GitHub release, and
//! which of them are on the phone.
//!
//! An AAP plugin is an app of its own: Android does not let one app load another app's native code, so a plugin
//! answers as a service (`org.androidaudioplugin.AudioPluginService.V4`) and a host reaches it over Binder
//! (<https://androidaudioplugin.org>, `aap-core`, MIT). This module lists the plugin apps and installs them; making
//! them play needs the AAP host, which this build does not have yet (`docs/PLUGINS.md`, section 3).

use std::sync::{Mutex, MutexGuard, OnceLock};

/// What a plugin is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Instrument,
    Effect,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Instrument => "Instrument",
            Kind::Effect => "Effect",
        }
    }
}

/// One AAP plugin app: its name, what it is, the app's package name (how an installed one is told) and the GitHub
/// release APK the Install button downloads.
pub struct Plugin {
    pub name: &'static str,
    pub kind: Kind,
    pub package: &'static str,
    pub url: &'static str,
}

/// Every AAP plugin found for Android (the ports `aap-core`'s list of plugins and hosts names, `docs/PLUGINS.md`),
/// each from its own GitHub release: those projects publish a debug APK there, the same APK Google Play ships for the
/// ones on the Play Store.
pub const PLUGINS: &[Plugin] = &[
    Plugin {
        name: "Surge XT",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.surge_xt",
        url: "https://github.com/atsushieno/aap-juce-surge/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Dexed",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.dexed",
        url: "https://github.com/atsushieno/aap-juce-dexed/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Odin 2",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.odin2",
        url: "https://github.com/atsushieno/aap-juce-odin2/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Vaporizer 2",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.vaporizer2",
        url: "https://github.com/atsushieno/aap-juce-vaporizer2/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "OB-Xf",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.ob_xf",
        url: "https://github.com/atsushieno/aap-juce-ob-xf/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Wavetable",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.wavetable",
        url: "https://github.com/atsushieno/aap-juce-wavetable/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "ADLplug-AE",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.adlplug_ae",
        url: "https://github.com/atsushieno/aap-juce-adlplug-ae/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Altar",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.altar",
        url: "https://github.com/atsushieno/aap-juce-altar/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "FableSynth",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.fablesynth",
        url: "https://github.com/atsushieno/aap-juce-fablesynth/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Audible Planets",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.audibleplanets",
        url: "https://github.com/atsushieno/aap-juce-audible-planets/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "USF2Plugin",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.usf2plugin",
        url: "https://github.com/atsushieno/aap-juce-usf2plugin/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "VMPC-JUCE",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.vmpc",
        url: "https://github.com/atsushieno/aap-juce-vmpc/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "OS-251",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.juce.os251",
        url: "https://github.com/atsushieno/aap-juce-os251/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "String Machine",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.lv2.string_machine",
        url: "https://github.com/atsushieno/aap-lv2-string-machine/releases/download/v0.8.0/app-debug.apk",
    },
    Plugin {
        name: "Sfizz",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.ports.lv2.sfizz",
        url: "https://github.com/atsushieno/aap-lv2-sfizz/releases/download/v0.8.0/app-debug.apk",
    },
    Plugin {
        name: "Sfizz: Virtual Playing Orchestra",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.sfz.vpo3",
        url: "https://github.com/atsushieno/aap-sfz-vpo3/releases/download/v0.2.0.1/app-debug.apk",
    },
    Plugin {
        name: "Sfizz: Salamander Drumkit",
        kind: Kind::Instrument,
        package: "org.androidaudioplugin.sfz.salamanderdrumkit",
        url: "https://github.com/atsushieno/aap-sfz-salamander-drumkit/releases/download/v0.2.0.1/app-debug.apk",
    },
    Plugin {
        name: "Airwindows",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.airwindows",
        url: "https://github.com/atsushieno/aap-airwindows/releases/download/v0.13.0/app-debug.apk",
    },
    Plugin {
        name: "Cmajor",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.cmajor",
        url: "https://github.com/atsushieno/aap-cmajor/releases/download/v0.13.0/app-debug.apk",
    },
    Plugin {
        name: "MDA-LV2",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.lv2.mda_lv2",
        url: "https://github.com/atsushieno/aap-lv2-mda/releases/download/v0.8.0/app-debug.apk",
    },
    Plugin {
        name: "BYOD",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.byod",
        url: "https://github.com/atsushieno/aap-juce-byod/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "ZLEqualizer",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.zlequalizer",
        url: "https://github.com/atsushieno/aap-juce-zlequalizer/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Frequalizer",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.frequalizer",
        url: "https://github.com/atsushieno/aap-juce-frequalizer/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "Dusk Audio",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.dusk_audio_plugins",
        url: "https://github.com/atsushieno/aap-juce-dusk-audio-plugins/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "ÆLAPSE",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.aelapse",
        url: "https://github.com/atsushieno/aap-juce-aelapse/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "OWMB",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.owmb",
        url: "https://github.com/atsushieno/aap-juce-owmb/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "ysfx",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.ysfx",
        url: "https://github.com/atsushieno/aap-juce-ysfx/releases/download/v0.10.0/app-debug.apk",
    },
    Plugin {
        name: "TONE3000",
        kind: Kind::Effect,
        package: "org.androidaudioplugin.ports.juce.tone3000",
        url: "https://github.com/atsushieno/aap-juce-tone3000/releases/download/v0.10.0/app-debug.apk",
    },
];

/// How long [`refresh`] waits before asking the phone again (the settings tab shows on every frame).
#[cfg(target_os = "android")]
const REFRESH_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// What the last [`refresh`] found, and the install running, if one is.
#[derive(Default)]
struct State {
    /// The package names of the AAP plugin apps installed on the phone.
    installed: Vec<String>,
    /// The plugin index being downloaded or handed to the installer, and what to show for it.
    job: Option<(usize, &'static str)>,
    /// Why the last install could not start or finish, until the next one.
    error: Option<String>,
    /// When the phone was last asked.
    #[cfg(target_os = "android")]
    asked: Option<std::time::Instant>,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}

fn lock() -> MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|err| err.into_inner())
}

fn is_installed(s: &State, package: &str) -> bool {
    s.installed.iter().any(|p| p == package)
}

/// Asks the phone which AAP plugin apps are installed (`HoneydewActivity.aapPlugins`), at most every
/// [`REFRESH_AFTER`]: the settings tab calls this on each frame it shows.
pub fn refresh() {
    #[cfg(target_os = "android")]
    {
        {
            let mut s = lock();
            if s.asked.is_some_and(|at| at.elapsed() < REFRESH_AFTER) {
                return;
            }
            s.asked = Some(std::time::Instant::now());
        }
        let installed = crate::android::aap_plugins();
        lock().installed = installed;
    }
}

/// Whether plugin `index` is installed on the phone.
pub fn installed(index: usize) -> bool {
    let s = lock();
    PLUGINS
        .get(index)
        .is_some_and(|plugin| is_installed(&s, plugin.package))
}

/// How many of [`PLUGINS`] are installed.
pub fn installed_count() -> usize {
    let s = lock();
    (PLUGINS.iter())
        .filter(|plugin| is_installed(&s, plugin.package))
        .count()
}

/// What an install of plugin `index` is doing, while one is.
pub fn busy(index: usize) -> Option<&'static str> {
    let s = lock();
    s.job.and_then(|(at, what)| (at == index).then_some(what))
}

/// Why the last install could not start or finish, until the next one.
pub fn error() -> Option<String> {
    lock().error.clone()
}

/// Downloads plugin `index`'s APK into the update folder and hands it to the system's installer, on a worker
/// ([`crate::update::install`]'s route: `HoneydewUpdate` serves that folder to the installer).
pub fn install(index: usize) {
    let Some(plugin) = PLUGINS.get(index) else {
        return;
    };
    {
        let mut s = lock();
        if s.job.is_some() || is_installed(&s, plugin.package) {
            return;
        }
        s.error = None;
        s.job = Some((index, "Downloading…"));
    }
    #[cfg(target_os = "android")]
    std::thread::spawn(move || {
        let result = fetch(index, plugin);
        let mut s = lock();
        s.job = None;
        if let Err(err) = result {
            s.error = Some(err);
        }
    });
    #[cfg(not(target_os = "android"))]
    {
        let mut s = lock();
        s.job = None;
        s.error = Some("Android only".into());
    }
}

/// The download and the install of plugin `index`, on a worker: what went wrong.
#[cfg(target_os = "android")]
fn fetch(index: usize, plugin: &'static Plugin) -> Result<(), String> {
    let dir = crate::android::update_dir().ok_or("The app has no update folder")?;
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    let file = dir.join(format!("{}.apk", plugin.package));
    let _ = std::fs::remove_file(&file);
    if let Some(why) = crate::android::download(plugin.url, &file.to_string_lossy()) {
        return Err(format!("The download failed ({why})"));
    }
    {
        let mut s = lock();
        if s.job.is_some_and(|(at, _)| at == index) {
            s.job = Some((index, "Installing…"));
        }
    }
    match crate::android::install_apk(&file).map_err(|err| err.to_string())? {
        true => Ok(()),
        false => Err(format!(
            "Allow {} to install apps, then tap the plugin again.",
            crate::APP_NAME
        )),
    }
}
