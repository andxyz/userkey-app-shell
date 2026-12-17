use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, Entity, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, Menu, MenuItem, ParentElement as _, QuitMode, Render, Styled as _, Subscription,
    Task, TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowOptions, actions, div,
    prelude::FluentBuilder as _, px, rgb, size,
};
use gpui_libghostty::{TerminalColor, TerminalConfiguration, TerminalOptions, TerminalTheme};

use crate::{
    bundle,
    config::{self, AppConfig, Saved},
    picker::{Picker, PickerEvent},
    theme::Themes,
};

#[allow(deprecated)] // gpui-libghostty 0.4.1 uses old GPUI names
mod terminal {
    gpui_libghostty::bind_gpui!(gpui);
}
use terminal::Terminal;

actions!(
    userkey_app_shell,
    [Quit, Hide, CloseWindow, SwitchTheme, ShowLicenses]
);

const TITLE_BAR: f32 = 28.0; // the macOS standard
const EXIT_POLL: Duration = Duration::from_millis(200); // the terminal has no exit event

pub fn run(app: AppConfig) {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            cx.bind_keys([
                KeyBinding::new("cmd-q", Quit, None),
                KeyBinding::new("cmd-h", Hide, None),
                KeyBinding::new("cmd-w", CloseWindow, None),
                KeyBinding::new("cmd-shift-t", SwitchTheme, None),
            ]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_action(|_: &Hide, cx| cx.hide());
            let name = app.app_name();
            let mut app_menu = Vec::new();
            if let Some(licenses) = bundle::resource(bundle::LICENSES) {
                cx.on_action(move |_: &ShowLicenses, cx| cx.open_with_system(&licenses));
                app_menu.push(MenuItem::action("Licenses", ShowLicenses));
                app_menu.push(MenuItem::separator());
            }
            app_menu.extend([
                MenuItem::action(format!("Hide {name}"), Hide),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {name}"), Quit),
            ]);
            cx.set_menus([
                Menu::new(name.clone()).items(app_menu),
                Menu::new("View").items([MenuItem::action("Switch Theme…", SwitchTheme)]),
                Menu::new("Window").items([MenuItem::action("Close", CloseWindow)]),
            ]);

            let bounds = Bounds::centered(None, size(px(app.width), px(app.height)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.0), px(200.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some(name.into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };
            let window = cx.open_window(options, |window, cx| {
                cx.new(|cx| Shell::new(app, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = window.await {
                    eprintln!("userkey-app-shell: open window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
}

struct Shell {
    app: AppConfig,
    themes: Themes,
    saved: Saved,
    theme: TerminalTheme,
    terminal: Result<Entity<Terminal>, String>, // the window shows the error
    picker: Option<(Entity<Picker>, Subscription)>,
    _appearance: Subscription,
    _exit_watch: Task<()>,
}

impl Shell {
    fn new(app: AppConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let themes = Themes::user();
        let saved = Saved::load(&config::config_dir(), &app.bundle_id);
        let theme = themes.resolve(
            &[saved.theme.as_deref(), app.theme.as_deref()],
            is_dark(window),
        );

        let mut options = TerminalOptions::new(app.command_line(), app.working_directory());
        options.quiet_login = true;
        options.configuration = TerminalConfiguration::UserDefaultWithOverride(theme);
        let terminal = Terminal::spawn(options, window, cx);
        if let Err(error) = &terminal {
            eprintln!("userkey-app-shell: {error}");
        }

        let _appearance = cx.observe_window_appearance(window, |shell: &mut Self, window, cx| {
            shell.restore_theme(window, cx);
        });
        let _exit_watch = cx.spawn(async move |shell, cx| {
            loop {
                cx.background_executor().timer(EXIT_POLL).await;
                let Ok(exited) = shell.update(cx, |shell, cx| {
                    matches!(&shell.terminal, Ok(terminal) if !terminal.read(cx).is_alive())
                }) else {
                    break;
                };
                if exited {
                    cx.update(|cx| cx.quit());
                    break;
                }
            }
        });

        Self {
            app,
            themes,
            saved,
            theme,
            terminal,
            picker: None,
            _appearance,
            _exit_watch,
        }
    }

    fn restore_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        let choices = [self.saved.theme.as_deref(), self.app.theme.as_deref()];
        let theme = self.themes.resolve(&choices, is_dark(window));
        self.set_theme(theme, cx);
    }

    fn set_theme(&mut self, theme: TerminalTheme, cx: &mut Context<Self>) {
        self.theme = theme;
        if let Ok(terminal) = &self.terminal
            && let Err(error) = terminal.update(cx, |terminal, _| terminal.update_theme(theme))
        {
            eprintln!("userkey-app-shell: {error}");
        }
        if let Some((picker, _)) = &self.picker {
            picker.update(cx, |picker, cx| picker.set_colors(Colors::new(&theme), cx));
        }
        cx.notify();
    }

    fn toggle_picker(&mut self, _: &SwitchTheme, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_some() {
            self.restore_theme(window, cx);
            self.close_picker(window, cx);
            return;
        }
        let names = self.themes.names();
        let current = self.saved.theme.clone().or_else(|| self.app.theme.clone());
        let colors = Colors::new(&self.theme);
        let picker = cx.new(|cx| Picker::new(names, current.as_deref(), colors, cx));
        picker.update(cx, |picker, cx| picker.focus(window, cx));
        let events = cx.subscribe_in(&picker, window, Self::on_picker_event);
        self.picker = Some((picker, events));
        cx.notify();
    }

    fn on_picker_event(
        &mut self,
        _: &Entity<Picker>,
        event: &PickerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PickerEvent::Preview(Some(name)) => match self.themes.load(name, is_dark(window)) {
                Ok(theme) => self.set_theme(theme, cx),
                Err(error) => eprintln!("userkey-app-shell: {error:#}"),
            },
            PickerEvent::Preview(None) => {
                let theme = self
                    .themes
                    .resolve(&[self.app.theme.as_deref()], is_dark(window));
                self.set_theme(theme, cx);
            }
            PickerEvent::Keep(name) => {
                self.saved.theme = name.clone();
                let stored = self.saved.store(&config::config_dir(), &self.app.bundle_id);
                if let Err(error) = stored {
                    eprintln!("userkey-app-shell: save theme: {error:#}");
                }
                self.restore_theme(window, cx);
                self.close_picker(window, cx);
            }
            PickerEvent::Cancel => {
                self.restore_theme(window, cx);
                self.close_picker(window, cx);
            }
        }
    }

    fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        if let Ok(terminal) = &self.terminal {
            terminal.update(cx, |terminal, cx| terminal.focus(window, cx));
        }
        cx.notify();
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = Colors::new(&self.theme);
        let terminal = div().flex_1().min_w_0().h_full();
        let terminal = match &self.terminal {
            Ok(view) => terminal.child(view.clone()),
            Err(error) => terminal.p_4().child(error.clone()),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .text_color(colors.foreground)
            .on_action(cx.listener(Self::toggle_picker))
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
            .when(!window.is_fullscreen(), |root| {
                root.child(
                    div()
                        .h(px(TITLE_BAR))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(colors.muted)
                        .child(self.app.app_name()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(terminal)
                    .children(self.picker.as_ref().map(|(picker, _)| picker.clone())),
            )
    }
}

fn is_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub selected: Hsla,
}

impl Colors {
    pub fn new(theme: &TerminalTheme) -> Self {
        let mix = |amount| mix(theme.background, theme.foreground, amount);
        Self {
            background: mix(0.0),
            foreground: mix(1.0),
            muted: mix(0.65),
            border: mix(0.18),
            selected: mix(0.22),
        }
    }
}

fn mix(from: TerminalColor, to: TerminalColor, amount: f32) -> Hsla {
    let channel =
        |from: u8, to: u8| (f32::from(from) * (1.0 - amount) + f32::from(to) * amount) as u32;
    let (r, g, b) = (
        channel(from.r, to.r),
        channel(from.g, to.g),
        channel(from.b, to.b),
    );
    rgb(r << 16 | g << 8 | b).into()
}
