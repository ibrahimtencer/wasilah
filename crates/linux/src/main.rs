mod instance;
mod keys;
mod output;
mod portal;
mod preferences;
mod renderer;
mod repaint;
mod shape;
mod signals;
mod upgrade;
mod window;
mod x11;

const HELP: &str = "Usage: wasilah [--show | --no-show]
       wasilah --default-settings | --default-keymap | --check-keymap

Starts the launcher, or shows or hides the window of the one already running.

  --show              show the window on start, whatever show-on-startup says
  --no-show           start hidden, whatever show-on-startup says
  --default-settings  print the default settings file, with its comments
  --default-keymap    print the default keymap file
  --check-keymap      print the problems in the keymap file, or say there are none
  --help              print this help
  --version           print the version

To save a default file, redirect it, as in: wasilah --default-keymap > wasilah_keymap.conf";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    if has("--help") || has("-h") {
        println!("{HELP}");
    } else if has("--version") {
        println!("wasilah {}", env!("CARGO_PKG_VERSION"));
    } else if has("--default-settings") {
        print!("{}", wasilah_desktop::settings::DEFAULT_FILE);
    } else if has("--default-keymap") {
        print!("{}", wasilah_desktop::loading::default_keymap_text());
    } else if has("--check-keymap") {
        match wasilah_desktop::loading::check_keymap(&wasilah_desktop::paths::paths(), keys::platform_name) {
            Ok(message) => println!("{message}"),
            Err(problems) => {
                eprintln!("{problems}");
                std::process::exit(1);
            }
        }
    } else if let Some(unknown) = arguments.iter().find(|argument| !["--show", "--no-show"].contains(&argument.as_str())) {
        eprintln!("wasilah: unknown option {unknown}\n\n{HELP}");
        std::process::exit(2);
    } else if instance::inherit() || !instance::send("toggle") {
        //a startup notification id inherited from a terminal would steer the window to that terminal's workspace
        signals::block();
        unsafe {
            std::env::remove_var("DESKTOP_STARTUP_ID");
            std::env::remove_var("XDG_ACTIVATION_TOKEN");
        }
        renderer::choose();
        let show = if has("--show") { Some(true) } else if has("--no-show") { Some(false) } else { None };
        let application = gtk::Application::new(Some("com.wasilah.Wasilah"), gtk::gio::ApplicationFlags::NON_UNIQUE);
        relm4::RelmApp::from_app(application).with_args(vec![]).visible_on_activate(false).run::<window::Launcher>(show);
        instance::close();
    }
}
