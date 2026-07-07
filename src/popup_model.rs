pub const FLOAT_TIMER_MS: u32 = 16;
const SPEED_UNIT_MS: f32 = 50.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PopupMotion {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    width: i32,
    height: i32,
}

impl PopupMotion {
    pub fn new(x: i32, y: i32, width: i32, height: i32, speed: i32) -> Self {
        let speed = speed.clamp(1, 20) as f32;
        Self {
            x: x as f32,
            y: y as f32,
            dx: speed,
            dy: speed,
            width,
            height,
        }
    }

    pub fn advance(
        &mut self,
        work: RectI,
        elapsed_ms: u32,
        pointer: Option<(i32, i32)>,
    ) -> (i32, i32) {
        let current = RectI::new(
            self.x.round() as i32,
            self.y.round() as i32,
            self.x.round() as i32 + self.width,
            self.y.round() as i32 + self.height,
        );
        if pointer
            .map(|(x, y)| current.contains(x, y))
            .unwrap_or(false)
        {
            return (current.left, current.top);
        }

        let step = elapsed_ms as f32 / SPEED_UNIT_MS;
        self.x += self.dx * step;
        self.y += self.dy * step;

        let min_x = work.left as f32;
        let max_x = (work.right - self.width).max(work.left) as f32;
        if self.x <= min_x || self.x >= max_x {
            self.dx = -self.dx;
            self.x = self.x.clamp(min_x, max_x);
        }

        let min_y = work.top as f32;
        let max_y = (work.bottom - self.height).max(work.top) as f32;
        if self.y <= min_y || self.y >= max_y {
            self.dy = -self.dy;
            self.y = self.y.clamp(min_y, max_y);
        }

        (self.x.round() as i32, self.y.round() as i32)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PopupLayout {
    pub message: RectI,
    pub button: RectI,
}

pub fn popup_layout(client_width: i32, client_height: i32) -> PopupLayout {
    let margin = 20;
    let bottom_margin = 16;
    let button_width = 120.min((client_width - margin * 2).max(80));
    let button_height = 30;
    let button_left = (client_width - button_width) / 2;
    let button_top = (client_height - bottom_margin - button_height).max(64);

    PopupLayout {
        message: RectI::new(
            margin,
            18,
            (client_width - margin).max(margin),
            (button_top - 12).max(50),
        ),
        button: RectI::new(
            button_left,
            button_top,
            button_left + button_width,
            button_top + button_height,
        ),
    }
}
