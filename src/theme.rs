use iced::theme::Palette;
use iced::widget::{button, checkbox, container, scrollable, text_input};
use iced::{color, Background, Border, Color, Shadow, Theme};

// ── Paleta Minimalista Negro / Gris / Verde Esmeralda ─────────────────────────
pub const BG_DEEP: Color = color!(0x09090b); // Negro mate principal
pub const SURFACE_SIDEBAR: Color = color!(0x0c0c0f); // Carbón oscuro barra lateral
pub const SURFACE_CARD: Color = color!(0x111114); // Superficie carbón base
pub const SURFACE_CARD_ALT: Color = color!(0x18181b); // Superficie elevada / hover
pub const SURFACE_INPUT: Color = color!(0x0f0f12); // Campos de entrada
pub const BORDER_SUBTLE: Color = color!(0x27272a); // Borde hairline
pub const BORDER_BRIGHT: Color = color!(0x3f3f46); // Borde destacado

// Único acento principal: Verde Esmeralda
pub const EMERALD: Color = color!(0x10b981);
pub const EMERALD_BRIGHT: Color = color!(0x22c55e);
pub const EMERALD_SOFT: Color = color!(0x34d399);

// Rojo exclusivamente para errores / acciones destructivas
pub const DANGER: Color = color!(0xef4444);

// Jerarquía tipográfica monocromática
pub const TEXT_PRIMARY: Color = color!(0xfafafa);
pub const TEXT_SECONDARY: Color = color!(0xa1a1aa);
pub const TEXT_MUTED: Color = color!(0x71717a);

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn app_theme() -> Theme {
    Theme::custom(
        "SafeTune Minimal".to_string(),
        Palette {
            background: BG_DEEP,
            text: TEXT_PRIMARY,
            primary: EMERALD,
            success: EMERALD_BRIGHT,
            danger: DANGER,
        },
    )
}

// ── Contenedores / Fondos ─────────────────────────────────────────────────────
pub fn app_background(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_DEEP)),
        text_color: Some(TEXT_PRIMARY),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_SIDEBAR)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn header_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn card_maybe_highlight_style(accent: Option<Color>) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| match accent {
        Some(a) => container::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            border: Border {
                color: with_alpha(a, 0.55),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
            text_color: Some(TEXT_PRIMARY),
        },
        None => card_style(_theme),
    }
}

pub fn dry_run_panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x0d1210))),
        border: Border {
            color: with_alpha(EMERALD, 0.55),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn metric_chip_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(BG_DEEP)),
        border: Border {
            color: with_alpha(accent, 0.30),
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn badge_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.12))),
        border: Border {
            color: with_alpha(accent, 0.40),
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(accent),
    }
}

pub fn gauge_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn active_bar_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn accent_strip_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

// ── Botones con respuesta táctil clara ────────────────────────────────────────
pub fn btn_primary(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(EMERALD)),
            text_color: color!(0x04120c),
            border: Border {
                color: EMERALD_SOFT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(EMERALD_BRIGHT)),
            text_color: color!(0x020c08),
            border: Border {
                color: color!(0x86efac),
                width: 1.2,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0x059669))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: EMERALD_BRIGHT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_accent(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.14))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: with_alpha(accent, 0.55),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(accent)),
            text_color: BG_DEEP,
            border: Border {
                color: TEXT_PRIMARY,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.78))),
            text_color: BG_DEEP,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_secondary(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_BRIGHT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(color!(0x27272a))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: EMERALD,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0x09090b))),
            text_color: EMERALD_SOFT,
            border: Border {
                color: EMERALD_BRIGHT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(SURFACE_CARD)),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_danger(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(DANGER, 0.14))),
            text_color: color!(0xfca5a5),
            border: Border {
                color: with_alpha(DANGER, 0.55),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(DANGER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: color!(0xfca5a5),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0xdc2626))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: DANGER,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(SURFACE_CARD_ALT)),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn btn_nav(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(color!(0x14241e))),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: EMERALD_SOFT,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(color!(0x0d1b16))),
                    text_color: EMERALD_BRIGHT,
                    border: Border {
                        color: EMERALD,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                _ => button::Style {
                    background: Some(Background::Color(color!(0x101d18))),
                    text_color: EMERALD_SOFT,
                    border: Border {
                        color: with_alpha(EMERALD, 0.45),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        } else {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(SURFACE_CARD_ALT)),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: BORDER_BRIGHT,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(color!(0x1f1f23))),
                    text_color: EMERALD_SOFT,
                    border: Border {
                        color: with_alpha(EMERALD, 0.50),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                _ => button::Style {
                    background: Some(Background::Color(Color::TRANSPARENT)),
                    text_color: TEXT_SECONDARY,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
    }
}

pub fn btn_filter_pill(active: bool, accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        let pressed = matches!(status, button::Status::Pressed);
        if active {
            button::Style {
                background: Some(Background::Color(if pressed {
                    accent
                } else {
                    with_alpha(accent, if hovered { 0.28 } else { 0.16 })
                })),
                text_color: if pressed { BG_DEEP } else { TEXT_PRIMARY },
                border: Border {
                    color: if hovered { EMERALD_BRIGHT } else { accent },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                shadow: Shadow::default(),
            }
        } else {
            button::Style {
                background: Some(Background::Color(if pressed {
                    color!(0x27272a)
                } else if hovered {
                    SURFACE_CARD_ALT
                } else {
                    SURFACE_CARD
                })),
                text_color: if hovered || pressed {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                },
                border: Border {
                    color: if hovered {
                        with_alpha(accent, 0.60)
                    } else {
                        BORDER_SUBTLE
                    },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                shadow: Shadow::default(),
            }
        }
    }
}

// ── Text Input / Checkbox / Scrollable ────────────────────────────────────────
pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => EMERALD,
        text_input::Status::Hovered => BORDER_BRIGHT,
        _ => BORDER_SUBTLE,
    };

    text_input::Style {
        background: Background::Color(SURFACE_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: with_alpha(EMERALD, 0.35),
    }
}

pub fn checkbox_style(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    match status {
        checkbox::Status::Active { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked { EMERALD } else { SURFACE_INPUT }),
            icon_color: BG_DEEP,
            border: Border {
                color: if is_checked { EMERALD_BRIGHT } else { BORDER_BRIGHT },
                width: 1.5,
                radius: 4.0.into(),
            },
            text_color: Some(TEXT_PRIMARY),
        },
        checkbox::Status::Hovered { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                EMERALD_BRIGHT
            } else {
                SURFACE_CARD_ALT
            }),
            icon_color: BG_DEEP,
            border: Border {
                color: EMERALD_SOFT,
                width: 1.5,
                radius: 4.0.into(),
            },
            text_color: Some(TEXT_PRIMARY),
        },
        checkbox::Status::Disabled { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                with_alpha(EMERALD, 0.35)
            } else {
                SURFACE_CARD
            }),
            icon_color: BG_DEEP,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(TEXT_MUTED),
        },
    }
}

pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
            with_alpha(EMERALD, 0.65)
        }
        scrollable::Status::Active => with_alpha(BORDER_BRIGHT, 0.75),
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
