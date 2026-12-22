use std::f32::consts::{FRAC_PI_2, TAU};

use iced::mouse;
use iced::widget::canvas::{self, path::Arc as CanvasArc, Canvas, Frame, Geometry, Path, Stroke};
use iced::{color, Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme};

use crate::theme;

// ── Gauge circular continuo de puntuación de optimización (0–100%) ────────────
pub struct ScoreGauge {
    pub display_score: f32,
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
        let radius = (bounds.width.min(bounds.height) / 2.0) - 11.0;

        let clamped = self.display_score.clamp(0.0, 100.0);
        let accent = if clamped >= 75.0 {
            theme::EMERALD_BRIGHT
        } else if clamped >= 35.0 {
            theme::EMERALD
        } else {
            theme::EMERALD_SOFT
        };

        // Anillo sutil exterior
        let outer = Path::circle(center, radius + 6.5);
        frame.stroke(
            &outer,
            Stroke::default()
                .with_width(1.0)
                .with_color(theme::BORDER_SUBTLE),
        );

        // Pista de fondo continua
        let track = Path::circle(center, radius);
        frame.stroke(
            &track,
            Stroke::default()
                .with_width(7.5)
                .with_color(color!(0x1f1f23)),
        );

        // Arco continuo único (sin segmentos ni efecto punteado)
        let ratio = clamped / 100.0;
        if ratio > 0.005 {
            let start = -FRAC_PI_2;
            let sweep = ratio * TAU;

            let arc_path = if ratio >= 0.998 {
                Path::circle(center, radius)
            } else {
                Path::new(|b| {
                    b.arc(CanvasArc {
                        center,
                        radius,
                        start_angle: Radians(start),
                        end_angle: Radians(start + sweep),
                    });
                })
            };

            // Resplandor suave continuo
            frame.stroke(
                &arc_path,
                Stroke::default()
                    .with_width(12.5)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_line_join(canvas::LineJoin::Round)
                    .with_color(theme::with_alpha(accent, 0.16)),
            );

            // Arco principal continuo
            frame.stroke(
                &arc_path,
                Stroke::default()
                    .with_width(7.5)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_line_join(canvas::LineJoin::Round)
                    .with_color(accent),
            );

            // Punto indicador final
            let end_angle = start + sweep;
            let end_pt = Point::new(
                center.x + radius * end_angle.cos(),
                center.y + radius * end_angle.sin(),
            );
            let dot = Path::circle(end_pt, 3.8);
            frame.fill(&dot, theme::TEXT_PRIMARY);
        }

        // Texto central: porcentaje animado
        frame.fill_text(canvas::Text {
            content: format!("{}%", clamped.round() as u32),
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
    display_score: f32,
    applied_count: usize,
    total_count: usize,
) -> Element<'a, Message> {
    Canvas::new(ScoreGauge {
        display_score,
        applied_count,
        total_count,
    })
    .width(Length::Fixed(120.0))
    .height(Length::Fixed(120.0))
    .into()
}

// ── Sparkline minimalista en vivo (CPU% / RAM%) ──────────────────────────────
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

        // Fondo carbón mate
        frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), color!(0x09090b));

        // Cuadrícula sutil al 50%
        let mid_y = h * 0.5;
        let grid = Path::line(Point::new(0.0, mid_y), Point::new(w, mid_y));
        frame.stroke(
            &grid,
            Stroke::default()
                .with_width(0.8)
                .with_color(color!(0x27272a)),
        );

        // Línea base nítida
        let base_y = h - 1.5;
        let baseline = Path::line(Point::new(0.0, base_y), Point::new(w, base_y));
        frame.stroke(
            &baseline,
            Stroke::default()
                .with_width(1.0)
                .with_color(color!(0x3f3f46)),
        );

        if self.samples.is_empty() {
            return vec![frame.into_geometry()];
        }

        let pad_top = 3.0;
        let pad_bottom = 2.5;
        let usable_h = (h - pad_top - pad_bottom).max(2.0);
        let count = self.samples.len();

        let points: Vec<Point> = if count == 1 {
            let v = self.samples[0].clamp(0.0, 100.0) / 100.0;
            let y = h - pad_bottom - v * usable_h;
            vec![Point::new(0.0, y), Point::new(w, y)]
        } else {
            let step_x = w / (count - 1) as f32;
            self.samples
                .iter()
                .enumerate()
                .map(|(i, val)| {
                    let v = val.clamp(0.0, 100.0) / 100.0;
                    Point::new(i as f32 * step_x, h - pad_bottom - v * usable_h)
                })
                .collect()
        };

        // Área rellena suave bajo la curva
        let area = Path::new(|b| {
            b.move_to(Point::new(points[0].x, base_y));
            for p in &points {
                b.line_to(*p);
            }
            if let Some(last) = points.last() {
                b.line_to(Point::new(last.x, base_y));
            }
            b.close();
        });
        frame.fill(&area, theme::with_alpha(self.stroke_color, 0.20));

        // Línea principal continua y nítida
        let line = Path::new(|b| {
            b.move_to(points[0]);
            for p in &points[1..] {
                b.line_to(*p);
            }
        });
        frame.stroke(
            &line,
            Stroke::default()
                .with_width(2.0)
                .with_line_join(canvas::LineJoin::Round)
                .with_line_cap(canvas::LineCap::Round)
                .with_color(self.stroke_color),
        );

        // Punto final brillante
        if let Some(last) = points.last() {
            let halo = Path::circle(*last, 4.2);
            frame.fill(&halo, theme::with_alpha(self.stroke_color, 0.35));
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
