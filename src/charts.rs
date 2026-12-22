use std::f32::consts::{FRAC_PI_2, TAU};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::{color, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme;

// ── Gauge circular de puntuación de optimización (0–100%) ────────────────────
pub struct ScoreGauge {
    pub score: u32,
    pub applied_count: usize,
    pub total_count: usize,
}

impl<Message> canvas::Program<Message> for ScoreGauge {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0) - 10.0;

        let accent = match self.score {
            80..=100 => theme::EMERALD,
            50..=79 => theme::CYAN,
            25..=49 => theme::AMBER,
            _ => theme::INDIGO_SOFT,
        };

        // Pista de fondo
        let track = Path::circle(center, radius);
        frame.stroke(
            &track,
            Stroke::default()
                .with_width(8.0)
                .with_color(color!(0x1c2840)),
        );

        // Anillo sutil exterior decorativo
        let outer = Path::circle(center, radius + 6.5);
        frame.stroke(
            &outer,
            Stroke::default()
                .with_width(1.0)
                .with_color(theme::with_alpha(accent, 0.25)),
        );

        // Arco de progreso segmentado suavemente
        let ratio = (self.score.min(100) as f32) / 100.0;
        if ratio > 0.005 {
            let start = -FRAC_PI_2;
            let sweep = ratio * TAU;
            let steps = 48usize;
            let mut prev = Point::new(
                center.x + radius * start.cos(),
                center.y + radius * start.sin(),
            );
            let active_steps = ((steps as f32) * ratio).ceil().max(1.0) as usize;
            let seg = sweep / active_steps as f32;

            // Glow suave
            let glow_path = Path::new(|b| {
                b.move_to(prev);
                for i in 1..=active_steps {
                    let a = start + seg * i as f32;
                    b.line_to(Point::new(
                        center.x + radius * a.cos(),
                        center.y + radius * a.sin(),
                    ));
                }
            });
            frame.stroke(
                &glow_path,
                Stroke::default()
                    .with_width(13.0)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_color(theme::with_alpha(accent, 0.18)),
            );

            // Arco principal
            for i in 1..=active_steps {
                let a = start + seg * i as f32;
                let next = Point::new(
                    center.x + radius * a.cos(),
                    center.y + radius * a.sin(),
                );
                let line = Path::line(prev, next);
                frame.stroke(
                    &line,
                    Stroke::default()
                        .with_width(8.0)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_color(accent),
                );
                prev = next;
            }

            // Punto brillante final
            let dot = Path::circle(prev, 4.5);
            frame.fill(&dot, theme::TEXT_PRIMARY);
        }

        // Texto central: porcentaje
        frame.fill_text(canvas::Text {
            content: format!("{}%", self.score),
            position: Point::new(center.x, center.y - 6.0),
            color: theme::TEXT_PRIMARY,
            size: 24.0.into(),
            horizontal_alignment: iced::alignment::Horizontal::Center,
            vertical_alignment: iced::alignment::Vertical::Center,
            ..Default::default()
        });

        frame.fill_text(canvas::Text {
            content: format!("{}/{} activos", self.applied_count, self.total_count),
            position: Point::new(center.x, center.y + 15.0),
            color: theme::TEXT_SECONDARY,
            size: 11.0.into(),
            horizontal_alignment: iced::alignment::Horizontal::Center,
            vertical_alignment: iced::alignment::Vertical::Center,
            ..Default::default()
        });

        vec![frame.into_geometry()]
    }
}

pub fn score_gauge<'a, Message: 'a>(
    score: u32,
    applied_count: usize,
    total_count: usize,
) -> Element<'a, Message> {
    Canvas::new(ScoreGauge {
        score,
        applied_count,
        total_count,
    })
    .width(Length::Fixed(118.0))
    .height(Length::Fixed(118.0))
    .into()
}

// ── Sparkline en vivo (CPU% / RAM%) ──────────────────────────────────────────
pub struct Sparkline {
    pub samples: Vec<f32>,
    pub stroke_color: Color,
}

impl<Message> canvas::Program<Message> for Sparkline {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        // Fondo sutil
        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(w, h),
            color!(0x070d19, 0.55),
        );

        // Líneas de cuadrícula horizontales (50% y 100%)
        let mid_y = h * 0.5;
        let grid = Path::line(Point::new(0.0, mid_y), Point::new(w, mid_y));
        frame.stroke(
            &grid,
            Stroke::default()
                .with_width(0.8)
                .with_color(color!(0x1e293b, 0.7)),
        );

        if self.samples.is_empty() {
            return vec![frame.into_geometry()];
        }

        let pad_y = 3.0;
        let usable_h = (h - pad_y * 2.0).max(2.0);
        let count = self.samples.len();
        let points: Vec<Point> = if count == 1 {
            let v = (self.samples[0].clamp(0.0, 100.0)) / 100.0;
            let y = h - pad_y - v * usable_h;
            vec![Point::new(0.0, y), Point::new(w, y)]
        } else {
            let step_x = w / (count - 1) as f32;
            self.samples
                .iter()
                .enumerate()
                .map(|(i, val)| {
                    let v = val.clamp(0.0, 100.0) / 100.0;
                    Point::new(i as f32 * step_x, h - pad_y - v * usable_h)
                })
                .collect()
        };

        // Área rellena bajo la curva
        let area = Path::new(|b| {
            b.move_to(Point::new(points[0].x, h));
            for p in &points {
                b.line_to(*p);
            }
            b.line_to(Point::new(points.last().unwrap().x, h));
            b.close();
        });
        frame.fill(&area, theme::with_alpha(self.stroke_color, 0.18));

        // Línea principal
        let line = Path::new(|b| {
            b.move_to(points[0]);
            for p in &points[1..] {
                b.line_to(*p);
            }
        });
        frame.stroke(
            &line,
            Stroke::default()
                .with_width(1.8)
                .with_line_join(canvas::LineJoin::Round)
                .with_line_cap(canvas::LineCap::Round)
                .with_color(self.stroke_color),
        );

        // Punto final brillante
        if let Some(last) = points.last() {
            let glow = Path::circle(*last, 4.0);
            frame.fill(&glow, theme::with_alpha(self.stroke_color, 0.32));
            let dot = Path::circle(*last, 2.2);
            frame.fill(&dot, theme::TEXT_PRIMARY);
        }

        vec![frame.into_geometry()]
    }
}

pub fn sparkline<'a, Message: 'a>(
    samples: &[f32],
    stroke_color: Color,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    Canvas::new(Sparkline {
        samples: samples.to_vec(),
        stroke_color,
    })
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .into()
}
