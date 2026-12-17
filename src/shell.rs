use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, KeyBinding,
    Menu, MenuItem, ParentElement as _, QuitMode, Render, Styled as _, Task, TitlebarOptions,
    Window, WindowBounds, WindowOptions, actions, div, px, rgb, size,
};
use gpui_libghostty::{TerminalConfiguration, TerminalOptions};

use crate::config::AppConfig;

#[allow(deprecated)] // gpui-libghostty 0.4.1 uses old GPUI names
mod terminal {
    gpui_libghostty::bind_gpui!(gpui);
}
use terminal::Terminal;

actions!(app_shell, [Quit, Hide, CloseWindow]);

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
                    ..Default::default()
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
    terminal: Result<Entity<Terminal>, String>, // the window shows the error
    _exit_watch: Task<()>,
}

impl Shell {
    fn new(app: AppConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut options = TerminalOptions::new(app.command_line(), app.working_directory());
        options.quiet_login = true;
        options.configuration = TerminalConfiguration::UserDefault;
        let terminal = Terminal::spawn(options, window, cx);
        if let Err(error) = &terminal {
            eprintln!("app-shell: {error}");
        }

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
            terminal,
            _exit_watch,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()));
        match &self.terminal {
            Ok(view) => root.child(view.clone()),
            Err(error) => root
                .p_4()
                .bg(rgb(0x282c34))
                .text_color(rgb(0xffffff))
                .child(error.clone()),
        }
    }
}
