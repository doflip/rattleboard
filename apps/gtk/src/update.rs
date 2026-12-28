//! Updating from Settings, only when asked: finds the newest release on GitHub, checks its download and puts
//! its two programs in place of the running ones. `curl` and `tar` do the fetching and unpacking.

use std::cell::Cell;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use gtk::prelude::*;
use gtk::{gio, glib};
use gtk4 as gtk;
use serde_json::Value;

use crate::{A, ui};

const RELEASES: &str = "https://api.github.com/repos/doflip/rattleboard/releases?per_page=30";
const PROGRAMS: [&str; 2] = ["rattleboard", "rattleboard-app"];

/// The release this was built as, which the release workflow sets. A build from the sources has none.
const VERSION: Option<&str> = option_env!("RATTLEBOARD_RELEASE");

static PROGRAM: OnceLock<Option<PathBuf>> = OnceLock::new();

thread_local! {
    static RESTART: Cell<bool> = const { Cell::new(false) };
}

/// Keeps where this program is. After an update its own file is gone, and Linux no longer says.
pub fn remember_program() {
    PROGRAM.get_or_init(|| std::env::current_exe().ok());
}

/// Starts the new version in place of this one, if someone asked to. Call it when the app has ended.
pub fn restart_if_wanted() {
    if RESTART.get()
        && let Some(program) = PROGRAM.get().cloned().flatten()
    {
        let error = Command::new(&program).exec();
        eprintln!("rattleboard-app: Couldn't start {}: {error}", program.display());
    }
}

/// The folder to update: one in the user's home that has both programs. Others belong to a package manager.
fn folder() -> Option<PathBuf> {
    let folder = PROGRAM.get()?.as_ref()?.parent()?;
    let ours = folder.starts_with(glib::home_dir()) && PROGRAMS.iter().all(|name| folder.join(name).is_file());
    ours.then(|| folder.to_path_buf())
}

/// `v1.2.3` or `v1.2.3-beta.4` in the order of releases: a beta comes before its final version.
fn order(tag: &str) -> Option<[u32; 4]> {
    let text = tag.strip_prefix('v').unwrap_or(tag);
    let (numbers, beta) = match text.split_once("-beta.") {
        Some((numbers, beta)) => (numbers, beta.parse().ok()?),
        None => (text, u32::MAX),
    };
    let mut parts = numbers.split('.').map(|part| part.parse::<u32>().ok());
    let order = [parts.next()??, parts.next()??, parts.next()??, beta];
    parts.next().is_none().then_some(order)
}

#[derive(Debug, Clone, PartialEq)]
struct Release {
    version: String,
    notes: String,
    package: String,
    checksum: String,
}

/// The newest release after `current` that has the app. The repository also has releases of the compiler.
fn newest(releases: &Value, current: &str) -> Option<Release> {
    let current = order(current)?;
    let found = releases.as_array()?.iter().filter_map(|release| {
        let version = release["tag_name"].as_str()?.strip_prefix('v')?;
        let order = order(version).filter(|order| *order > current && release["draft"] != true)?;
        let name = format!("rattleboard-{version}-linux-x86_64.tar.gz");
        let address = |name: &str| {
            let asset = release["assets"].as_array()?.iter().find(|asset| asset["name"] == name)?;
            asset["browser_download_url"].as_str().map(str::to_string)
        };
        let found = Release {
            version: version.to_string(),
            notes: release["body"].as_str().unwrap_or_default().trim().to_string(),
            package: address(&name)?,
            checksum: address(&format!("{name}.sha256"))?,
        };
        Some((order, found))
    });
    found.max_by_key(|(order, _)| *order).map(|(_, release)| release)
}

fn run(command: &mut Command) -> Result<Vec<u8>, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|error| format!("Couldn't start {name}: {error}."))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(if said.trim().is_empty() { format!("{name} failed.") } else { said.trim().to_string() })
}

fn fetch(address: &str) -> Result<Vec<u8>, String> {
    let mut curl = Command::new("curl");
    curl.args(["--fail", "--silent", "--show-error", "--location", "--connect-timeout", "15", "--max-time", "300"]);
    // A test's own server is the only one without TLS.
    if std::env::var_os("RATTLEBOARD_RELEASES").is_none() {
        curl.args(["--proto", "=https"]);
    }
    run(curl.arg("--").arg(address))
}

fn check(current: &str) -> Result<Option<Release>, String> {
    let address = std::env::var("RATTLEBOARD_RELEASES").unwrap_or_else(|_| RELEASES.to_string());
    let releases = serde_json::from_slice(&fetch(&address)?).map_err(|error| format!("GitHub's answer: {error}."))?;
    Ok(newest(&releases, current))
}

/// Downloads `release` and puts its programs into `folder`. The old ones are kept in `previous`.
fn install(release: &Release, folder: &Path, previous: &Path) -> Result<(), String> {
    let package = fetch(&release.package)?;
    let wanted = String::from_utf8_lossy(&fetch(&release.checksum)?).split_whitespace().next().map(str::to_string);
    let sum = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, &package);
    if wanted.is_none() || sum.as_deref() != wanted.as_deref() {
        return Err("The download doesn't match its checksum, so nothing was changed.".into());
    }
    // Beside the programs, so that moving the new ones into place can't stop halfway through a file.
    let work = folder.join(format!(".rattleboard-update-{}", std::process::id()));
    let done = unpack(&package, &work)
        .and_then(|()| replace(&work, folder, previous).map_err(|error| format!("Couldn't replace the app: {error}.")));
    let _ = std::fs::remove_dir_all(&work);
    done
}

fn unpack(package: &[u8], work: &Path) -> Result<(), String> {
    let archive = work.join("package.tar.gz");
    std::fs::create_dir(work)
        .and_then(|()| std::fs::write(&archive, package))
        .map_err(|error| format!("Couldn't write to {}: {error}.", work.display()))?;
    run(Command::new("tar")
        .args(["--strip-components=1", "--no-same-owner", "-xzf"])
        .arg(&archive)
        .arg("-C")
        .arg(work))?;
    // One that can't run here must not replace one that does.
    run(Command::new(work.join(PROGRAMS[0])).arg("version")).map_err(|error| format!("The new version: {error}"))?;
    if work.join(PROGRAMS[1]).is_file() { Ok(()) } else { Err("The download has no app in it.".into()) }
}

/// Both programs or neither: they speak to each other, so versions can't be mixed.
fn replace(new: &Path, folder: &Path, previous: &Path) -> io::Result<()> {
    std::fs::create_dir_all(previous)?;
    for name in PROGRAMS {
        std::fs::copy(folder.join(name), previous.join(name))?;
    }
    for (at, name) in PROGRAMS.iter().enumerate() {
        if let Err(error) = std::fs::rename(new.join(name), folder.join(name)) {
            for name in &PROGRAMS[..at] {
                std::fs::copy(previous.join(name), new.join(name))?;
                std::fs::rename(new.join(name), folder.join(name))?;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Settings' Updates: the version, and a button that checks, then updates, then restarts.
pub fn section(app: &A) -> gtk::Box {
    let section = ui::vbox(6);
    let row = ui::hbox(8);
    let name = ui::lbl(&format!("Version {}", VERSION.unwrap_or("from the sources")), "");
    name.set_hexpand(true);
    row.append(&name);
    section.append(&row);
    let says = ui::wrapped("", "dim small", 48);
    says.set_selectable(true);
    let (Some(version), Some(folder)) = (VERSION, folder()) else {
        says.set_text("It is updated the way it was installed.");
        section.append(&says);
        return section;
    };

    let step = gtk::Button::with_label("Check for updates");
    step.add_css_class("ob-pill");
    row.append(&step);
    says.set_visible(false);
    section.append(&says);
    let found: Cell<Option<Release>> = Cell::new(None);
    let updated = Cell::new(false);
    let (a, found, updated) = (app.clone(), std::rc::Rc::new(found), std::rc::Rc::new(updated));
    step.connect_clicked(move |step| {
        if updated.get() {
            RESTART.set(true);
            return a.win.close();
        }
        let say = |text: &str| {
            says.set_text(text);
            says.set_visible(true);
        };
        let release = found.take();
        if release.is_some() && !a.write_backup("before update") {
            found.set(release);
            return say("Couldn't back up your board first, so nothing was changed.");
        }
        step.set_sensitive(false);
        say(if release.is_some() { "Downloading and installing…" } else { "Checking…" });
        let (step, says, folder) = (step.clone(), says.clone(), folder.clone());
        let (found, updated) = (found.clone(), updated.clone());
        let previous = Path::new(&a.store_path).parent().unwrap_or(Path::new(".")).join("Previous version");
        glib::spawn_future_local(async move {
            let text = match release {
                None => match gio::spawn_blocking(move || check(version)).await {
                    Ok(Ok(Some(release))) => {
                        step.set_label(&format!("Update to {}", release.version));
                        let notes = release.notes.clone();
                        found.set(Some(release));
                        if notes.is_empty() { "A new version is ready to download.".into() } else { notes }
                    }
                    Ok(Ok(None)) => "This is the newest version.".into(),
                    Ok(Err(error)) => format!("Couldn't check for updates. {error}"),
                    Err(_) => "Couldn't check for updates.".into(),
                },
                Some(release) => {
                    let wanted = release.clone();
                    match gio::spawn_blocking(move || install(&wanted, &folder, &previous)).await {
                        Ok(Ok(())) => {
                            updated.set(true);
                            step.set_label("Restart now");
                            format!("{} is installed. It starts the next time you open Rattleboard.", release.version)
                        }
                        failed => {
                            found.set(Some(release));
                            failed.ok().and_then(Result::err).unwrap_or_else(|| "The update failed.".into())
                        }
                    }
                }
            };
            says.set_text(&text);
            step.set_sensitive(true);
        });
    });
    section
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, app: bool) -> Value {
        let name = format!("rattleboard-{}-linux-x86_64.tar.gz", tag.trim_start_matches('v'));
        let asset = |name: &str| json!({"name": name, "browser_download_url": format!("https://x/{name}")});
        let assets =
            if app { vec![asset(&name), asset(&format!("{name}.sha256"))] } else { vec![asset("rattleboard")] };
        json!({"tag_name": tag, "draft": false, "body": " Notes ", "assets": assets})
    }

    #[test]
    fn finds_the_newest_release_that_has_the_app() {
        assert!(order("v0.0.1-beta.10") > order("v0.0.1-beta.9"));
        assert!(order("0.0.1") > order("0.0.1-beta.10") && order("0.1.0-beta.1") > order("0.0.9"));
        for tag in ["rattle-3237c14", "v1.2", "v1.2.3.4", "v1.2.x", "v1.2.3-rc.1", ""] {
            assert_eq!(order(tag), None, "{tag}");
        }
        let mut draft = release("v9.0.0", true);
        draft["draft"] = true.into();
        let all = json!([
            release("rattle-3237c14", false),
            release("v0.0.1-beta.2", true),
            release("v0.0.1-beta.10", true),
            release("v0.0.2-beta.1", false),
            draft,
        ]);
        let found = newest(&all, "0.0.1-beta.2").unwrap();
        assert_eq!((found.version.as_str(), found.notes.as_str()), ("0.0.1-beta.10", "Notes"));
        assert_eq!(found.checksum, "https://x/rattleboard-0.0.1-beta.10-linux-x86_64.tar.gz.sha256");
        assert_eq!(newest(&all, "0.0.1-beta.10"), None);
    }

    #[test]
    fn replaces_both_programs_or_neither() {
        let base = std::env::temp_dir().join(format!("rattleboard-update-test-{}", std::process::id()));
        let (new, folder, previous) = (base.join("new"), base.join("bin"), base.join("old"));
        for dir in [&new, &folder] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let read = |dir: &Path| PROGRAMS.map(|name| std::fs::read_to_string(dir.join(name)).unwrap());
        for name in PROGRAMS {
            std::fs::write(folder.join(name), "one").unwrap();
        }
        // The app is missing, so the command must go back to what it was.
        std::fs::write(new.join(PROGRAMS[0]), "two").unwrap();
        assert!(replace(&new, &folder, &previous).is_err());
        assert_eq!(read(&folder), ["one", "one"]);
        for name in PROGRAMS {
            std::fs::write(new.join(name), "two").unwrap();
        }
        replace(&new, &folder, &previous).unwrap();
        assert_eq!(
            (read(&folder), read(&previous)),
            (["two", "two"].map(String::from), ["one", "one"].map(String::from))
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
