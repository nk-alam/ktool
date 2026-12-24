//! Hardware-accelerated / tiny-skia vector widgets built on `iced::widget::canvas`.
//! Every widget keeps zero idle allocations and adapts dynamically to Dark/Light themes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineDash, Path, Stroke};
use iced::{Color, Element, Length, Point, Radians, Rectangle, Size, Theme, mouse};

/// Minimalist, professional drop-zone frame with subtle ambient glow, crisp dashed
/// border, and animated corner brackets that expand & brighten smoothly on hover/drag.
#[derive(Debug, Clone, Copy)]
pub struct DropZoneBackdrop {
    /// Smoothly interpolated 0.0 (idle) → 1.0 (drag/file hover).
    pub hover: f32,
    /// Continuous phase in radians for subtle breathing glow and ambient sweep.
    pub phase: f32,
    /// Whether packages are currently being extracted/read.
    pub loading: bool,
    /// Corner radius in logical pixels.
    pub radius: f32,
}

impl<Message> canvas::Program<Message> for DropZoneBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        if w < 16.0 || h < 16.0 {
            return vec![frame.into_geometry()];
        }

        let is_dark = theme.extended_palette().is_dark;
        let accent = super::primary_text(theme);
        let bg_base = super::surface_card(theme);
        let stroke_base = super::border_color(theme);
        let t = self.hover.clamp(0.0, 1.0);
        let inset = 1.5;
        let rect_size = Size::new((w - inset * 2.0).max(1.0), (h - inset * 2.0).max(1.0));
        let top_left = Point::new(inset, inset);

        // Rounded card background.
        let card_path = Path::rounded_rectangle(top_left, rect_size, self.radius.into());
        frame.fill(&card_path, bg_base);

        // Subtle vertical luminance sheen for physical depth.
        let top_tint = if is_dark {
            Color::WHITE.scale_alpha(0.025 + 0.04 * t)
        } else {
            accent.scale_alpha(0.02 + 0.04 * t)
        };
        let bot_tint = if is_dark {
            accent.scale_alpha(0.015 + 0.08 * t)
        } else {
            accent.scale_alpha(0.005 + 0.05 * t)
        };
        let sheen = canvas::Gradient::from(
            canvas::gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h))
                .add_stop(0.0, top_tint)
                .add_stop(0.55, Color::TRANSPARENT)
                .add_stop(1.0, bot_tint),
        );
        frame.fill(&card_path, sheen);

        // Soft animated radial spotlight behind the drop icon (concentric translucent discs
        // render smoothly on both wgpu and tiny-skia backends).
        let breath = 0.5 + 0.5 * self.phase.sin();
        let glow_alpha = if self.loading {
            0.12 + 0.05 * breath
        } else {
            (if is_dark { 0.045 } else { 0.03 }) + 0.02 * breath + 0.095 * t
        };
        let center = Point::new(w * 0.5, h * 0.36);
        let glow_radius = (w.min(h) * (0.46 + 0.08 * t)).max(76.0);
        frame.with_clip(
            Rectangle {
                x: inset,
                y: inset,
                width: rect_size.width,
                height: rect_size.height,
            },
            |frame| {
                const RINGS: usize = 16;
                for i in (0..RINGS).rev() {
                    let frac = (i + 1) as f32 / RINGS as f32;
                    let r = glow_radius * frac;
                    let step_alpha = glow_alpha * (1.0 - frac * frac) * 0.18;
                    frame.fill(&Path::circle(center, r), accent.scale_alpha(step_alpha));
                }
            },
        );

        // Outer hairline border (transitions smoothly from dashed subtle → solid accent).
        let border_color = Color {
            r: stroke_base.r + (accent.r - stroke_base.r) * t,
            g: stroke_base.g + (accent.g - stroke_base.g) * t,
            b: stroke_base.b + (accent.b - stroke_base.b) * t,
            a: stroke_base.a * (1.0 - t)
                + (0.55 + 0.25 * t) * t
                + (0.10 * if self.loading { breath } else { 0.0 }),
        };

        if t < 0.85 && !self.loading {
            let mut dash = Stroke::default()
                .with_color(border_color)
                .with_width(1.25 + 0.5 * t)
                .with_line_cap(LineCap::Round);
            dash.line_dash = LineDash {
                segments: &[7.0, 6.0],
                offset: 0,
            };
            frame.stroke(&card_path, dash);
        } else {
            let solid = Stroke::default()
                .with_color(accent.scale_alpha(0.50 + 0.30 * t.max(if self.loading { 0.4 + 0.3 * breath } else { 0.0 })))
                .with_width(1.5);
            frame.stroke(&card_path, solid);
        }

        // Subtle rounded corner framing marks hugging the outer curvature harmoniously.
        let corner_pad = 16.0 - 2.0 * t;
        let arm = 12.0 + 6.0 * t;
        let arc_r = (self.radius - corner_pad * 0.55).clamp(6.0, 12.0);
        let corner_alpha = 0.20 + 0.55 * t + if self.loading { 0.20 * breath } else { 0.0 };
        let corner_stroke = Stroke::default()
            .with_color(accent.scale_alpha(corner_alpha.min(0.92)))
            .with_width(1.75)
            .with_line_cap(LineCap::Round);

        let corners = [
            // Top-left
            (
                Point::new(corner_pad, corner_pad + arc_r + arm * 0.65),
                Point::new(corner_pad, corner_pad + arc_r),
                Point::new(corner_pad, corner_pad),
                Point::new(corner_pad + arc_r, corner_pad),
                Point::new(corner_pad + arc_r + arm * 0.65, corner_pad),
            ),
            // Top-right
            (
                Point::new(w - corner_pad - arc_r - arm * 0.65, corner_pad),
                Point::new(w - corner_pad - arc_r, corner_pad),
                Point::new(w - corner_pad, corner_pad),
                Point::new(w - corner_pad, corner_pad + arc_r),
                Point::new(w - corner_pad, corner_pad + arc_r + arm * 0.65),
            ),
            // Bottom-right
            (
                Point::new(w - corner_pad, h - corner_pad - arc_r - arm * 0.65),
                Point::new(w - corner_pad, h - corner_pad - arc_r),
                Point::new(w - corner_pad, h - corner_pad),
                Point::new(w - corner_pad - arc_r, h - corner_pad),
                Point::new(w - corner_pad - arc_r - arm * 0.65, h - corner_pad),
            ),
            // Bottom-left
            (
                Point::new(corner_pad + arc_r + arm * 0.65, h - corner_pad),
                Point::new(corner_pad + arc_r, h - corner_pad),
                Point::new(corner_pad, h - corner_pad),
                Point::new(corner_pad, h - corner_pad - arc_r),
                Point::new(corner_pad, h - corner_pad - arc_r - arm * 0.65),
            ),
        ];
        for (s, q0, ctrl, q1, e) in corners {
            let p = Path::new(|builder| {
                builder.move_to(s);
                builder.line_to(q0);
                builder.quadratic_curve_to(ctrl, q1);
                builder.line_to(e);
            });
            frame.stroke(&p, corner_stroke);
        }

        vec![frame.into_geometry()]
    }
}

pub fn drop_zone_backdrop<'a, M: 'a>(
    hover: f32,
    phase: f32,
    loading: bool,
    radius: f32,
) -> Element<'a, M> {
    Canvas::new(DropZoneBackdrop {
        hover,
        phase,
        loading,
        radius,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// State of the circular progress ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RingState {
    Progress(f32), // 0.0..=1.0
    Success,
    Failed,
}

/// Antialiased vector circular progress ring with rounded caps, optional rotating
/// indeterminate sheen, and crisp checkmark / X glyph on completion.
#[derive(Debug, Clone, Copy)]
pub struct ProgressRing {
    pub state: RingState,
    pub spin_phase: f32,
    pub stroke_width: f32,
}

impl<Message> canvas::Program<Message> for ProgressRing {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let radius = (side * 0.5 - self.stroke_width).max(4.0);
        let palette = theme.palette();

        // Background track ring.
        let track = Path::circle(center, radius);
        frame.stroke(
            &track,
            Stroke::default()
                .with_color(palette.text.scale_alpha(0.09))
                .with_width(self.stroke_width),
        );

        match self.state {
            RingState::Progress(frac) => {
                let clamped = frac.clamp(0.0, 1.0);
                let accent = super::primary_text(theme);

                // Soft outer ambient halo.
                frame.stroke(
                    &track,
                    Stroke::default()
                        .with_color(accent.scale_alpha(0.06))
                        .with_width(self.stroke_width + 6.0),
                );

                // Indeterminate sweep when progress is near zero.
                if clamped <= 0.02 {
                    let start = self.spin_phase % TAU;
                    let arc = Path::new(|b| {
                        b.arc(canvas::path::Arc {
                            center,
                            radius,
                            start_angle: Radians(start),
                            end_angle: Radians(start + PI * 0.55),
                        });
                    });
                    frame.stroke(
                        &arc,
                        Stroke::default()
                            .with_color(accent)
                            .with_width(self.stroke_width)
                            .with_line_cap(LineCap::Round),
                    );
                } else {
                    let start = -FRAC_PI_2;
                    let end = start + TAU * clamped;
                    let arc = Path::new(|b| {
                        b.arc(canvas::path::Arc {
                            center,
                            radius,
                            start_angle: Radians(start),
                            end_angle: Radians(end),
                        });
                    });
                    frame.stroke(
                        &arc,
                        Stroke::default()
                            .with_color(accent)
                            .with_width(self.stroke_width)
                            .with_line_cap(LineCap::Round),
                    );

                    // Glowing tip indicator.
                    let tip = Point::new(center.x + radius * end.cos(), center.y + radius * end.sin());
                    let tip_glow = Path::circle(tip, self.stroke_width * 0.95);
                    frame.fill(&tip_glow, accent.scale_alpha(0.32));
                    let tip_dot = Path::circle(tip, self.stroke_width * 0.45);
                    frame.fill(&tip_dot, Color::WHITE);
                }
            }
            RingState::Success => {
                let ok = palette.success;
                let fill_disk = Path::circle(center, radius - self.stroke_width * 0.8);
                frame.fill(&fill_disk, ok.scale_alpha(0.12));
                frame.stroke(
                    &track,
                    Stroke::default()
                        .with_color(ok)
                        .with_width(self.stroke_width),
                );
                let check = Path::new(|b| {
                    b.move_to(Point::new(center.x - radius * 0.34, center.y + radius * 0.02));
                    b.line_to(Point::new(center.x - radius * 0.08, center.y + radius * 0.28));
                    b.line_to(Point::new(center.x + radius * 0.38, center.y - radius * 0.24));
                });
                frame.stroke(
                    &check,
                    Stroke::default()
                        .with_color(ok)
                        .with_width(self.stroke_width * 0.95)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(canvas::LineJoin::Round),
                );
            }
            RingState::Failed => {
                let err = super::danger_text(theme);
                let fill_disk = Path::circle(center, radius - self.stroke_width * 0.8);
                frame.fill(&fill_disk, err.scale_alpha(0.12));
                frame.stroke(
                    &track,
                    Stroke::default()
                        .with_color(err)
                        .with_width(self.stroke_width),
                );
                let d = radius * 0.27;
                let cross = Path::new(|b| {
                    b.move_to(Point::new(center.x - d, center.y - d));
                    b.line_to(Point::new(center.x + d, center.y + d));
                    b.move_to(Point::new(center.x + d, center.y - d));
                    b.line_to(Point::new(center.x - d, center.y + d));
                });
                frame.stroke(
                    &cross,
                    Stroke::default()
                        .with_color(err)
                        .with_width(self.stroke_width * 0.95)
                        .with_line_cap(LineCap::Round),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn progress_ring<'a, M: 'a>(
    size: f32,
    stroke_width: f32,
    state: RingState,
    spin_phase: f32,
) -> Element<'a, M> {
    Canvas::new(ProgressRing {
        state,
        spin_phase,
        stroke_width,
    })
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .into()
}

/// Crisp live radar status dot with expanding soft ring when pulsing.
#[derive(Debug, Clone, Copy)]
pub struct LiveDot {
    pub phase: f32,
    pub active: bool,
}

impl<Message> canvas::Program<Message> for LiveDot {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let max_r = bounds.width.min(bounds.height) * 0.5;
        let core_r = (max_r * 0.44).max(2.5);

        if self.active {
            let color = theme.palette().success;
            let wave = (self.phase % TAU) / TAU;
            let halo_r = core_r + (max_r - core_r) * wave;
            let halo_alpha = (1.0 - wave) * 0.45;
            frame.fill(&Path::circle(center, halo_r), color.scale_alpha(halo_alpha));
            frame.fill(&Path::circle(center, core_r), color);
        } else {
            frame.fill(
                &Path::circle(center, core_r),
                super::muted_text(theme).scale_alpha(0.65),
            );
        }

        vec![frame.into_geometry()]
    }
}

pub fn live_dot<'a, M: 'a>(box_size: f32, phase: f32, active: bool) -> Element<'a, M> {
    Canvas::new(LiveDot { phase, active })
        .width(Length::Fixed(box_size))
        .height(Length::Fixed(box_size))
        .into()
}

/// Minimal step indicator dots (for Onboarding & multi-step wizards).
pub fn step_dots<'a, M: 'a>(current: usize, total: usize) -> Element<'a, M> {
    struct Dots {
        current: usize,
        total: usize,
    }
    impl<M> canvas::Program<M> for Dots {
        type State = ();
        fn draw(
            &self,
            _state: &Self::State,
            renderer: &iced::Renderer,
            theme: &Theme,
            bounds: Rectangle,
            _cursor: mouse::Cursor,
        ) -> Vec<Geometry> {
            let mut frame = Frame::new(renderer, bounds.size());
            let gap = 8.0;
            let dot_h = 6.0;
            let active_w = 22.0;
            let idle_w = 6.0;
            let total_w = active_w
                + (self.total.saturating_sub(1) as f32) * (idle_w + gap);
            let mut x = (bounds.width - total_w) * 0.5;
            let y = (bounds.height - dot_h) * 0.5;
            let accent = super::primary_text(theme);
            let muted = theme.palette().text.scale_alpha(0.20);

            for i in 0..self.total {
                let w = if i == self.current { active_w } else { idle_w };
                let color = if i < self.current {
                    theme.palette().success
                } else if i == self.current {
                    accent
                } else {
                    muted
                };
                let pill = Path::rounded_rectangle(
                    Point::new(x, y),
                    Size::new(w, dot_h),
                    3.0.into(),
                );
                frame.fill(&pill, color);
                x += w + gap;
            }
            vec![frame.into_geometry()]
        }
    }

    Canvas::new(Dots { current, total })
        .width(Length::Fill)
        .height(Length::Fixed(12.0))
        .into()
}
