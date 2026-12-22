use iced::gradient;
use iced::theme::Palette;
use iced::widget::{button, checkbox, container, scrollable, text_input};
use iced::{color, Background, Border, Color, Radians, Shadow, Theme, Vector};

// ── Paleta Cyber Shield Emerald & Indigo ──────────────────────────────────────
pub const BG_DEEP: Color = color!(0x070b14);
pub const BG_SLATE: Color = color!(0x0f172a);
pub const SURFACE_SIDEBAR: Color = color!(0x0a101d, 0.96);
pub const SURFACE_CARD: Color = color!(0x111a2c, 0.86);
pub const SURFACE_CARD_ALT: Color = color!(0x152036, 0.92);
pub const SURFACE_INPUT: Color = color!(0x0c1424, 0.95);
pub const BORDER_SUBTLE: Color = color!(0x243249, 0.85);
pub const BORDER_BRIGHT: Color = color!(0x334155);

pub const EMERALD: Color = color!(0x10b981);
pub const EMERALD_SOFT: Color = color!(0x34d399);
pub const CYAN: Color = color!(0x06b6d4);
pub const CYAN_SOFT: Color = color!(0x22d3ee);
pub const INDIGO: Color = color!(0x6366f1);
pub const INDIGO_SOFT: Color = color!(0x818cf8);
pub const AMBER: Color = color!(0xf59e0b);
pub const ROSE: Color = color!(0xf43f5e);

pub const TEXT_PRIMARY: Color = color!(0xf8fafc);
pub const TEXT_SECONDARY: Color = color!(0x94a3b8);
pub const TEXT_MUTED: Color = color!(0x64748b);

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn app_theme() -> Theme {
    Theme::custom(
        "Cyber Shield".to_string(),
        Palette {
            background: BG_DEEP,
            text: TEXT_PRIMARY,
            primary: EMERALD,
            success: EMERALD,
            danger: ROSE,
        },
    )
}

// ── Contenedores / Fondos ─────────────────────────────────────────────────────
pub fn app_background(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Radians(2.4))
        .add_stop(0.0, BG_DEEP)
        .add_stop(0.55, color!(0x0b1222))
        .add_stop(1.0, BG_SLATE);

    container::Style {
        background: Some(Background::Gradient(grad.into())),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_SIDEBAR)),
        border: Border {
            color: with_alpha(INDIGO, 0.22),
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(4.0, 0.0),
            blur_radius: 18.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn header_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Radians(1.57))
        .add_stop(0.0, color!(0x10192b, 0.94))
        .add_stop(1.0, color!(0x121f36, 0.90));

    container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border {
            color: with_alpha(CYAN, 0.28),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(CYAN, 0.08),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 10.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn card_highlight_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    card_maybe_highlight_style(Some(accent))
}

pub fn card_maybe_highlight_style(accent: Option<Color>) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| match accent {
        Some(a) => container::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            border: Border {
                color: with_alpha(a, 0.45),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(a, 0.12),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            text_color: Some(TEXT_PRIMARY),
        },
        None => container::Style {
            background: Some(Background::Color(SURFACE_CARD)),
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            text_color: Some(TEXT_PRIMARY),
        },
    }
}

pub fn dry_run_panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x091321, 0.96))),
        border: Border {
            color: with_alpha(AMBER, 0.50),
            width: 1.2,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(AMBER, 0.10),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn metric_chip_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.10))),
        border: Border {
            color: with_alpha(accent, 0.34),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn badge_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.16))),
        border: Border {
            color: with_alpha(accent, 0.48),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(accent),
        ..Default::default()
    }
}

pub fn gauge_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x0d1526, 0.92))),
        border: Border {
            color: with_alpha(EMERALD, 0.28),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(EMERALD, 0.08),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn active_bar_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: with_alpha(accent, 0.70),
            offset: Vector::new(0.0, 0.0),
            blur_radius: 8.0,
        },
        ..Default::default()
    }
}

pub fn accent_strip_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

// ── Botones ───────────────────────────────────────────────────────────────────
pub fn btn_primary(_theme: &Theme, status: button::Status) -> button::Style {
    let base_grad = |c1: Color, c2: Color| {
        Background::Gradient(
            gradient::Linear::new(Radians(1.57))
                .add_stop(0.0, c1)
                .add_stop(1.0, c2)
                .into(),
        )
    };

    match status {
        button::Status::Active => button::Style {
            background: Some(base_grad(EMERALD, color!(0x059669))),
            text_color: color!(0x02120c),
            border: Border {
                color: with_alpha(EMERALD_SOFT, 0.65),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(EMERALD, 0.30),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(base_grad(EMERALD_SOFT, EMERALD)),
            text_color: color!(0x02120c),
            border: Border {
                color: color!(0x6ee7b7),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(EMERALD, 0.48),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 14.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0x047857))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: EMERALD,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(color!(0x1e293b))),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_accent(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.22))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: with_alpha(accent, 0.72),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, 0.20),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(accent)),
            text_color: BG_DEEP,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, 0.45),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 14.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.80))),
            text_color: BG_DEEP,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(color!(0x1e293b))),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_secondary(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(color!(0x172238))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: with_alpha(INDIGO_SOFT, 0.42),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(color!(0x1f2e4b))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: CYAN_SOFT,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(CYAN, 0.22),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0x0f182a))),
            text_color: CYAN_SOFT,
            border: Border {
                color: CYAN,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(color!(0x111827))),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_danger(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(ROSE, 0.18))),
            text_color: color!(0xfda4af),
            border: Border {
                color: with_alpha(ROSE, 0.58),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(ROSE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: color!(0xfb7185),
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(ROSE, 0.35),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 12.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0xbe123c))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: ROSE,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(color!(0x1e293b))),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_nav(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            let bg = match status {
                button::Status::Hovered => with_alpha(EMERALD, 0.22),
                _ => with_alpha(EMERALD, 0.16),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: EMERALD_SOFT,
                border: Border {
                    color: with_alpha(EMERALD, 0.45),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(EMERALD, 0.12),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 8.0,
                },
            }
        } else {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(with_alpha(INDIGO, 0.14))),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: with_alpha(INDIGO_SOFT, 0.30),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(with_alpha(INDIGO, 0.22))),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: with_alpha(INDIGO_SOFT, 0.40),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                _ => button::Style {
                    background: Some(Background::Color(Color::TRANSPARENT)),
                    text_color: TEXT_SECONDARY,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
    }
}

pub fn btn_filter_pill(active: bool, accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            button::Style {
                background: Some(Background::Color(with_alpha(accent, 0.24))),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: accent,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(accent, 0.22),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 6.0,
                },
            }
        } else {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hovered {
                    color!(0x1b2740)
                } else {
                    color!(0x0f172a, 0.72)
                })),
                text_color: if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
                border: Border {
                    color: if hovered {
                        with_alpha(accent, 0.50)
                    } else {
                        BORDER_SUBTLE
                    },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
            }
        }
    }
}

// ── Text Input / Checkbox / Scrollable ────────────────────────────────────────
pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => CYAN,
        text_input::Status::Hovered => with_alpha(CYAN, 0.55),
        _ => BORDER_BRIGHT,
    };

    text_input::Style {
        background: Background::Color(SURFACE_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: with_alpha(INDIGO, 0.45),
    }
}

pub fn checkbox_style(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    match status {
        checkbox::Status::Active { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked { EMERALD } else { SURFACE_INPUT }),
            icon_color: BG_DEEP,
            border: Border {
                color: if is_checked { EMERALD_SOFT } else { BORDER_BRIGHT },
                width: 1.5,
                radius: 5.0.into(),
            },
            text_color: Some(TEXT_PRIMARY),
        },
        checkbox::Status::Hovered { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                EMERALD_SOFT
            } else {
                color!(0x19253d)
            }),
            icon_color: BG_DEEP,
            border: Border {
                color: if is_checked { color!(0x6ee7b7) } else { CYAN },
                width: 1.5,
                radius: 5.0.into(),
            },
            text_color: Some(TEXT_PRIMARY),
        },
        checkbox::Status::Disabled { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                with_alpha(EMERALD, 0.4)
            } else {
                color!(0x111827)
            }),
            icon_color: BG_DEEP,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 5.0.into(),
            },
            text_color: Some(TEXT_MUTED),
        },
    }
}

pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
            with_alpha(CYAN, 0.65)
        }
        scrollable::Status::Active => with_alpha(BORDER_BRIGHT, 0.70),
    };

    let rail = scrollable::Rail {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}
