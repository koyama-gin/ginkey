//! Native Win32 Frameless No-Activate Touch Keyboard with Spring Bounce & Sound Feedback.
//! Applies WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW and returns MA_NOACTIVATE on WM_MOUSEACTIVATE.

pub const SPRING_RELEASE_FRAMES: &[(f32, f32)] = &[
    (1.2, 0.9),
    (-1.6, -0.4),
    (-0.7, -0.1),
    (0.4, 0.2),
    (0.0, 0.0),
];
