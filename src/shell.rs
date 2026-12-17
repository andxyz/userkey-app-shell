use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, Entity, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, Menu, MenuItem, ParentElement as _, QuitMode, Render, Styled as _, Subscription,
    Task, TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowOptions, actions, div,
    prelude::FluentBuilder as _, px, rgb, size,
};
use gpui_libghostty::{TerminalColor, TerminalConfiguration, TerminalOptions, TerminalTheme};

use crate::{config::AppConfig, theme::Themes};

#[allow(deprecated)] // gpui-libghostty 0.4.1 uses old GPUI names
mod terminal {
    gpui_libghostty::bind_gpui!(gpui);
}
use terminal::Terminal;

actions!(app_shell, [Quit, Hide, CloseWindow]);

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
            ]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_action(|_: &Hide, cx| cx.hide());
            cx.set_menus([
                Menu::new(app.name.clone()).items([
                    MenuItem::action(format!("Hide {}", app.name), Hide),
                    MenuItem::separator(),
                    MenuItem::action(format!("Quit {}", app.name), Quit),
                ]),
                Menu::new("Window").items([MenuItem::action("Close", CloseWindow)]),
            ]);

            let bounds = Bounds::centered(None, size(px(app.width), px(app.height)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.0), px(200.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some(app.name.clone().into()),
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
                    eprintln!("app-shell: open window: {error:#}");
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
    theme: TerminalTheme,
    terminal: Result<Entity<Terminal>, String>, // the window shows the error
    _appearance: Subscription,
    _exit_watch: Task<()>,
}

impl Shell {
    fn new(app: AppConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let themes = Themes::user();
        let theme = themes.resolve(&[app.theme.as_deref()], is_dark(window));

        let mut options = TerminalOptions::new(app.command_line(), app.working_directory());
        options.quiet_login = true;
        options.configuration = TerminalConfiguration::UserDefaultWithOverride(theme);
        let terminal = Terminal::spawn(options, window, cx);
        if let Err(error) = &terminal {
            eprintln!("app-shell: {error}");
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
            theme,
            terminal,
            _appearance,
            _exit_watch,
        }
    }

    fn restore_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        let theme = self
            .themes
            .resolve(&[self.app.theme.as_deref()], is_dark(window));
        self.theme = theme;
        if let Ok(terminal) = &self.terminal
            && let Err(error) = terminal.update(cx, |terminal, _| terminal.update_theme(theme))
        {
            eprintln!("app-shell: {error}");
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
                        .child(self.app.name.clone()),
                )
            })
            .child(div().flex_1().min_h_0().flex().child(terminal))
    }
}

fn is_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

#[derive(Clone, Copy)]
struct Colors {
    background: Hsla,
    foreground: Hsla,
    muted: Hsla,
}

impl Colors {
    fn new(theme: &TerminalTheme) -> Self {
        let mix = |amount| mix(theme.background, theme.foreground, amount);
        Self {
            background: mix(0.0),
            foreground: mix(1.0),
            muted: mix(0.65),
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
