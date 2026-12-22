use calloop::EventLoop;
use chuhui::{
    Canvas, Color, Node, NodeId, Paint, RectPaint, TextEngine, TextPaint, TextSpec, Tree,
    input::{AreaId, Input, InputEvent, MouseArea},
};
use platform::{Damage, Event, Platform, PointerKind, SurfaceId, WindowConfig};

const FONT: &str = "Adwaita Sans";
const BUTTON: (f32, f32) = (160.0, 44.0);

struct App {
    platform: Platform,
    window: SurfaceId,
    canvas: Option<Canvas>,
    tree: Tree,
    input: Input,
    engine: TextEngine,
    button: NodeId,
    area: AreaId,
    label: NodeId,
    count: u32,
    full: bool,
    running: bool,
}

impl App {
    fn new(mut platform: Platform) -> Self {
        let window = platform.create_window(&WindowConfig {
            title: "counter".into(),
            app_id: "chuhui.counter".into(),
            width: 320,
            height: 200,
            min_width: 200,
            min_height: 120,
        });
        let mut tree = Tree::new();
        let mut input = Input::new();
        let root = tree.root();
        let button = tree.add(
            root,
            Node::rect(
                0.0,
                0.0,
                BUTTON.0,
                BUTTON.1,
                RectPaint::solid(Color::rgb(0xa9b665), 10.0),
            ),
        );
        let area = input.add(MouseArea::new(button));
        let label = tree.add(button, Node::new(0.0, 0.0, 0.0, 0.0));
        let mut app = Self {
            platform,
            window,
            canvas: None,
            tree,
            input,
            engine: TextEngine::new(&[FONT, "Noto Sans", "DejaVu Sans"]),
            button,
            area,
            label,
            count: 0,
            full: true,
            running: true,
        };
        app.relabel();
        app
    }

    fn relabel(&mut self) {
        let spec = TextSpec::plain(
            format!("clicks: {}", self.count),
            FONT,
            15.0,
            Color::rgb(0x282828),
        );
        let size = self.engine.measure(&spec, 1.0);
        self.tree.set_pos(
            self.label,
            (BUTTON.0 - size.width) / 2.0,
            (BUTTON.1 - size.height) / 2.0,
        );
        self.tree.set_size(self.label, size.width, size.height);
        if let Some(node) = self.tree.get_mut(self.label) {
            node.paint = Paint::Text(TextPaint::new(spec));
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Configure { width, height, .. } => {
                self.canvas = Canvas::new(width, height);
                self.tree.set_pos(
                    self.button,
                    (width as f32 - BUTTON.0) / 2.0,
                    (height as f32 - BUTTON.1) / 2.0,
                );
                self.full = true;
            }
            Event::Pointer(pointer) => {
                let (x, y) = (pointer.x, pointer.y);
                let events = match pointer.kind {
                    PointerKind::Enter | PointerKind::Motion => self.input.motion(&self.tree, x, y),
                    PointerKind::Leave => self.input.leave(&self.tree),
                    PointerKind::Press(button) => self.input.press(&self.tree, button, x, y),
                    PointerKind::Release(button) => self.input.release(&self.tree, button, x, y),
                    PointerKind::Wheel { .. } => Vec::new(),
                };
                for event in events {
                    if matches!(event, InputEvent::Click(area, _) if area == self.area) {
                        self.count += 1;
                        self.relabel();
                    }
                }
                self.platform.set_cursor(self.input.cursor());
                let hovered = self.input.contains_mouse(self.area);
                let color = if hovered { 0xbdc97f } else { 0xa9b665 };
                self.tree.set_fill(self.button, Color::rgb(color));
            }
            Event::CloseRequested(_) | Event::Closed(_) => self.running = false,
            _ => {}
        }
    }

    fn draw(&mut self) {
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let mut damage = self.tree.collect_damage();
        if self.full {
            damage = Damage::full(canvas.width() as i32, canvas.height() as i32);
        }
        if damage.is_empty() {
            return;
        }
        canvas.render(&mut self.tree, &mut self.engine, &damage);
        self.full = !self
            .platform
            .present(self.window, canvas.data(), &damage, false);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<App> = EventLoop::try_new()?;
    let (platform, source) = Platform::connect()?;
    event_loop
        .handle()
        .insert_source(source, |_, queue, app: &mut App| {
            queue.dispatch_pending(&mut app.platform)
        })?;
    let mut app = App::new(platform);
    while app.running {
        for event in app.platform.take_events() {
            app.handle(event);
        }
        app.draw();
        event_loop.dispatch(None, &mut app)?;
    }
    Ok(())
}
